//! Estado da aplicação, independente do Tauri.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::capture::compare::{compare, Comparison};
use crate::capture::model::{LinkKind, Report};
use crate::capture::{Captures, Sources};
use crate::delta::Delta;
use crate::devices::{Arrival, ConnId, Device, Registry};
use crate::logs::store as logs;
use crate::network::store::{Stage, Store, Summary};
use crate::performance::store as performance;
use crate::protocol::{self, Event, NetworkEvent};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub port: u16,
    pub lan_access: bool,
    pub listening: bool,
    pub error: Option<String>,
    pub addresses: Vec<String>,
    /// Problema com um cliente, como uma versão de protocolo não suportada.
    pub warning: Option<String>,
}

/// Pedido para encerrar a conexão.
#[derive(Debug, PartialEq)]
pub struct Reject {
    pub code: u16,
    pub reason: String,
}

/// Lote enviado à interface. Com `reset`, substitui tudo o que ela tem.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UiBatch {
    pub reset: bool,
    pub devices: Option<Vec<Device>>,
    pub server: Option<ServerStatus>,
    pub network: Option<ListBatch<Summary>>,
    pub performance: Option<performance::Batch>,
    pub logs: Option<ListBatch<logs::Entry>>,
}

#[derive(Debug, Serialize)]
pub struct ListBatch<T> {
    pub upserted: Vec<T>,
    pub removed: Vec<u64>,
}

/// Altera cada evento antes de ele ser guardado.
pub type Filter = Box<dyn FnMut(&mut Event) + Send>;

#[derive(Default)]
pub struct Core {
    devices: Registry,
    pub network: Store,
    network_delta: Delta,
    pub performance: performance::Store,
    pub logs: logs::Store,
    devices_dirty: bool,
    server: ServerStatus,
    server_dirty: bool,
    next_conn: ConnId,
    /// Número do último evento recebido, de qualquer fonte e aparelho.
    arrivals: u64,
    captures: Captures,
    filter: Option<Filter>,
}

impl Core {
    /// Passa todo evento por `filter` na chegada: nada do que ele remover fica na memória.
    pub fn with_filter(filter: Filter) -> Self {
        Self {
            filter: Some(filter),
            ..Default::default()
        }
    }

    pub fn open_connection(&mut self) -> ConnId {
        self.next_conn += 1;
        self.next_conn
    }

    /// Mensagens inválidas, ou anteriores ao `hello`, são ignoradas.
    pub fn handle_message(&mut self, conn: ConnId, text: &str) -> Option<Reject> {
        let Ok(mut event) = serde_json::from_str::<Event>(text) else {
            return None;
        };
        if let Some(filter) = &mut self.filter {
            filter(&mut event);
        }
        self.arrivals += 1;
        let arrival = self.arrivals;
        match event {
            Event::Hello(hello) if hello.protocol != protocol::VERSION => {
                let reason = format!(
                    "Protocolo {} não suportado; este obtter usa o {}.",
                    hello.protocol,
                    protocol::VERSION
                );
                self.set_warning(Some(format!("Conexão recusada. {reason}")));
                return Some(Reject {
                    code: protocol::CLOSE_UNSUPPORTED_VERSION,
                    reason,
                });
            }
            Event::Hello(hello) => {
                let kind = match self.devices.hello(conn, hello) {
                    Arrival::New => LinkKind::Connected,
                    Arrival::Reconnected => LinkKind::Reconnected,
                    Arrival::Restarted => LinkKind::Restarted,
                };
                if let Some(device_id) = self.devices.device_of(conn) {
                    self.captures.link(device_id, kind, now_ms(), arrival);
                }
                self.devices_dirty = true;
                self.set_warning(None);
            }
            Event::NetworkRequest(event) => self.network_event(conn, Stage::Request, event),
            Event::NetworkResponse(event) => self.network_event(conn, Stage::Response, event),
            Event::NetworkError(event) => self.network_event(conn, Stage::Error, event),
            Event::PerformanceSample(sample) => {
                if let Some(device_id) = self.devices.device_of(conn) {
                    self.performance.push(device_id, sample, now_ms(), arrival);
                }
            }
            Event::NativeLogs(batch) => {
                if let Some(device_id) = self.devices.device_of(conn) {
                    self.logs.push(device_id, batch.entries, now_ms(), arrival);
                }
                if batch.dropped > 0 {
                    self.devices_dirty |= self.devices.logs_dropped(conn, batch.dropped);
                }
            }
            Event::NativeLogsStatus(status) => {
                self.devices_dirty |= self.devices.set_logs_status(conn, status);
            }
            Event::Dropped { count } => self.devices_dirty |= self.devices.dropped(conn, count),
            Event::Unknown => {}
        }
        None
    }

    fn network_event(&mut self, conn: ConnId, stage: Stage, event: NetworkEvent) {
        let Some(device_id) = self.devices.device_of(conn) else {
            return;
        };
        let changes = self.network.apply(device_id, stage, event, self.arrivals);
        changes
            .removed
            .into_iter()
            .for_each(|seq| self.network_delta.remove(seq));
        changes
            .upserted
            .into_iter()
            .for_each(|seq| self.network_delta.upsert(seq));
    }

    fn set_warning(&mut self, warning: Option<String>) {
        if self.server.warning != warning {
            self.server.warning = warning;
            self.server_dirty = true;
        }
    }

    pub fn close_connection(&mut self, conn: ConnId) {
        if let Some(device_id) = self.devices.close(conn) {
            for seq in self.network.interrupt(&device_id) {
                self.network_delta.upsert(seq);
            }
            self.arrivals += 1;
            self.captures
                .link(&device_id, LinkKind::Disconnected, now_ms(), self.arrivals);
            self.devices_dirty = true;
        }
    }

    pub fn clear_network(&mut self, device_id: Option<&str>) {
        for seq in self.network.clear(device_id) {
            self.network_delta.remove(seq);
        }
    }

    pub fn clear_performance(&mut self, device_id: Option<&str>) {
        self.performance.clear(device_id);
    }

    pub fn clear_logs(&mut self, device_id: Option<&str>) {
        self.logs.clear(device_id);
    }

    /// Todos os aparelhos vistos, conectados ou não.
    pub fn devices(&self) -> &[Device] {
        self.devices.all()
    }

    pub fn captures(&self) -> &Captures {
        &self.captures
    }

    /// Relatório congelado, para completar com dados de fora, como o stack trace do Metro.
    pub fn report_mut(&mut self, id: &str) -> Option<&mut Report> {
        self.captures.report_mut(id)
    }

    pub fn start_capture(
        &mut self,
        device_id: Option<&str>,
        label: Option<String>,
    ) -> Result<String, String> {
        let arrival = self.arrivals;
        let (captures, sources) = self.capture_sources(device_id)?;
        if !sources.device.connected {
            return Err(
                "O aparelho está desconectado. Abra o app antes de iniciar a captura.".into(),
            );
        }
        captures.start(sources, label, arrival)
    }

    /// Encerra a captura na primeira vez; depois, devolve o mesmo relatório.
    pub fn capture_report(&mut self, id: &str) -> Result<&Report, String> {
        if self.captures.report(id).is_none() {
            let device_id = self
                .captures
                .device_of(id)
                .ok_or_else(|| format!("Não existe uma captura com o id {id}."))?
                .to_string();
            let (captures, sources) = self.capture_sources(Some(&device_id))?;
            captures.finish(id, sources)?;
        }
        self.captures
            .report(id)
            .ok_or_else(|| format!("Não existe uma captura com o id {id}."))
    }

    pub fn report_last_error(&mut self, device_id: Option<&str>) -> Result<&Report, String> {
        let (captures, sources) = self.capture_sources(device_id)?;
        captures.around_last_error(sources)
    }

    pub fn report_last_minutes(
        &mut self,
        device_id: Option<&str>,
        minutes: u32,
    ) -> Result<&Report, String> {
        let (captures, sources) = self.capture_sources(device_id)?;
        captures.last_minutes(sources, minutes)
    }

    /// Encerra as duas capturas, se ainda estiverem abertas, e compara.
    pub fn compare_captures(&mut self, before: &str, after: &str) -> Result<Comparison, String> {
        // Uma cópia: encerrar a segunda pode descartar o relatório mais antigo.
        let before = self.capture_report(before)?.clone();
        compare(&before, self.capture_report(after)?)
    }

    /// Separa o que a captura altera do que ela só lê.
    fn capture_sources(
        &mut self,
        device_id: Option<&str>,
    ) -> Result<(&mut Captures, Sources<'_>), String> {
        let device = choose_device(self.devices.all(), device_id)?;
        let sources = Sources {
            device,
            network: &self.network,
            logs: &self.logs,
            performance: &self.performance,
            now: now_ms(),
        };
        Ok((&mut self.captures, sources))
    }

    pub fn server_status(&self) -> &ServerStatus {
        &self.server
    }

    pub fn set_server_status(&mut self, status: ServerStatus) {
        self.server = status;
        self.server_dirty = true;
    }

    pub fn snapshot(&mut self) -> UiBatch {
        // O snapshot já contém tudo o que estava pendente.
        self.network_delta.take();
        self.devices_dirty = false;
        self.server_dirty = false;
        UiBatch {
            reset: true,
            devices: Some(self.devices.list()),
            server: Some(self.server.clone()),
            network: Some(ListBatch {
                upserted: self.network.summaries(),
                removed: Vec::new(),
            }),
            performance: Some(self.performance.snapshot()),
            logs: Some(ListBatch {
                upserted: self.logs.snapshot(),
                removed: Vec::new(),
            }),
        }
    }

    pub fn flush(&mut self) -> Option<UiBatch> {
        if !self.devices_dirty
            && !self.server_dirty
            && self.network_delta.is_empty()
            && !self.performance.has_changes()
            && !self.logs.has_changes()
        {
            return None;
        }
        let network = (!self.network_delta.is_empty()).then(|| {
            let (upserted, removed) = self.network_delta.take();
            ListBatch {
                upserted: upserted
                    .into_iter()
                    .filter_map(|seq| self.network.get(seq).map(|e| e.summary()))
                    .collect(),
                removed,
            }
        });
        Some(UiBatch {
            reset: false,
            devices: std::mem::take(&mut self.devices_dirty).then(|| self.devices.list()),
            server: std::mem::take(&mut self.server_dirty).then(|| self.server.clone()),
            network,
            performance: self
                .performance
                .has_changes()
                .then(|| self.performance.take_changes()),
            logs: self.logs.has_changes().then(|| {
                let (upserted, removed) = self.logs.take_changes();
                ListBatch { upserted, removed }
            }),
        })
    }
}

/// Sem um id, vale o único aparelho conectado ou, sem nenhum, o único conhecido.
pub fn choose_device<'a>(devices: &'a [Device], id: Option<&str>) -> Result<&'a Device, String> {
    if let Some(id) = id {
        return devices
            .iter()
            .find(|d| d.id == id)
            .ok_or_else(|| format!("Não existe um aparelho com o id {id}."));
    }
    let connected: Vec<&Device> = devices.iter().filter(|d| d.connected).collect();
    match (connected.as_slice(), devices) {
        ([only], _) => Ok(only),
        ([], [only]) => Ok(only),
        ([], []) => Err("Nenhum aparelho se conectou ainda.".into()),
        _ => {
            let ids: Vec<&str> = devices.iter().map(|d| d.id.as_str()).collect();
            Err(format!(
                "Há mais de um aparelho. Informe um id: {}.",
                ids.join(", ")
            ))
        }
    }
}

fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}
