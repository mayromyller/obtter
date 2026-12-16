//! Estado da aplicação, independente do Tauri.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::delta::Delta;
use crate::devices::{ConnId, Device, Registry};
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
}

impl Core {
    pub fn open_connection(&mut self) -> ConnId {
        self.next_conn += 1;
        self.next_conn
    }

    /// Mensagens inválidas, ou anteriores ao `hello`, são ignoradas.
    pub fn handle_message(&mut self, conn: ConnId, text: &str) -> Option<Reject> {
        let Ok(event) = serde_json::from_str::<Event>(text) else {
            return None;
        };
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
                self.devices.hello(conn, hello);
                self.devices_dirty = true;
                self.set_warning(None);
            }
            Event::NetworkRequest(event) => self.network_event(conn, Stage::Request, event),
            Event::NetworkResponse(event) => self.network_event(conn, Stage::Response, event),
            Event::NetworkError(event) => self.network_event(conn, Stage::Error, event),
            Event::PerformanceSample(sample) => {
                if let Some(device_id) = self.devices.device_of(conn) {
                    self.performance.push(device_id, sample, now_ms());
                }
            }
            Event::NativeLogs(batch) => {
                if let Some(device_id) = self.devices.device_of(conn) {
                    self.logs.push(device_id, batch.entries, now_ms());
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
        let changes = self.network.apply(device_id, stage, event);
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

fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}
