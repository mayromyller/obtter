//! Capturas: um trecho dos eventos de um aparelho, com o relatório congelado no fim.
//!
//! A planejada é iniciada e encerrada de propósito e se delimita pela ordem de chegada.
//! A retroativa escolhe um trecho do que já está na memória, pelo relógio do aparelho.

pub mod compare;
pub mod facts;
pub mod model;
pub mod report;

use std::collections::{HashMap, VecDeque};

use crate::devices::Device;
use crate::logs::store as logs;
use crate::network::store as network;
use crate::performance::store as performance;
use model::{ErrorFact, ErrorKind, Evidence, Link, LinkKind, Loss, Origin, Report};

const MAX_REPORTS: usize = 20;
const MAX_LINKS: usize = 200;
const BEFORE_ERROR_MS: f64 = 60_000.0;
const AFTER_ERROR_MS: f64 = 5_000.0;
/// Erros mais próximos que isto do mais recente contam como o mesmo episódio.
const EPISODE_MS: f64 = 120_000.0;
/// O que terminou antes do início da captura, com esta folga, só chegou atrasado.
const LATE_MS: f64 = 2_000.0;

/// O que uma captura precisa ler. Só leitura: o que a interface recebe não muda.
#[derive(Clone, Copy)]
pub struct Sources<'a> {
    pub device: &'a Device,
    pub network: &'a network::Store,
    pub logs: &'a logs::Store,
    pub performance: &'a performance::Store,
    /// Relógio do computador, em ms desde a época.
    pub now: f64,
}

impl Sources<'_> {
    /// Quanto o relógio do computador está adiante do relógio do aparelho. O menor valor
    /// recente é o mais exato, porque o resto é demora na entrega.
    fn clock_offset(&self) -> f64 {
        self.performance
            .iter(&self.device.id)
            .rev()
            .take(10)
            .filter(|sample| sample.time > 0.0)
            .map(|sample| sample.at - sample.time)
            .min_by(f64::total_cmp)
            .unwrap_or(0.0)
    }
}

struct Active {
    id: String,
    label: Option<String>,
    device_id: String,
    arrival: u64,
    /// Relógio do aparelho.
    from: f64,
    dropped: u64,
    logs_dropped: u64,
}

#[derive(Default)]
pub struct Captures {
    active: Vec<Active>,
    /// Do mais antigo ao mais novo.
    reports: VecDeque<Report>,
    /// Por aparelho, no relógio do computador.
    links: HashMap<String, VecDeque<Link>>,
    next_id: u64,
}

impl Captures {
    pub fn link(&mut self, device_id: &str, kind: LinkKind, at: f64, arrival: u64) {
        let links = self.links.entry(device_id.to_string()).or_default();
        links.push_back(Link {
            time: at,
            kind,
            arrival,
        });
        if links.len() > MAX_LINKS {
            links.pop_front();
        }
    }

    /// Começa uma captura planejada. Uma por aparelho: a comparação exige trechos separados.
    pub fn start(
        &mut self,
        sources: Sources,
        label: Option<String>,
        arrival: u64,
    ) -> Result<String, String> {
        let device = sources.device;
        if let Some(open) = self.active.iter().find(|a| a.device_id == device.id) {
            return Err(format!(
                "A captura {} ainda está aberta neste aparelho. Peça o relatório dela antes de iniciar outra.",
                open.id
            ));
        }
        let id = self.new_id();
        self.active.push(Active {
            id: id.clone(),
            label,
            device_id: device.id.clone(),
            arrival,
            from: sources.now - sources.clock_offset(),
            dropped: device.dropped,
            logs_dropped: device.logs_dropped,
        });
        Ok(id)
    }

    /// Aparelho de uma captura ainda aberta.
    pub fn device_of(&self, id: &str) -> Option<&str> {
        let active = self.active.iter().find(|a| a.id == id)?;
        Some(&active.device_id)
    }

    pub fn active_ids(&self) -> Vec<&str> {
        self.active.iter().map(|a| a.id.as_str()).collect()
    }

    pub fn reports(&self) -> impl DoubleEndedIterator<Item = &Report> {
        self.reports.iter()
    }

    pub fn report(&self, id: &str) -> Option<&Report> {
        self.reports.iter().find(|report| report.id == id)
    }

    pub fn report_mut(&mut self, id: &str) -> Option<&mut Report> {
        self.reports.iter_mut().find(|report| report.id == id)
    }

    /// Encerra a captura e congela o relatório.
    pub fn finish(&mut self, id: &str, sources: Sources) -> Result<&Report, String> {
        let index = self
            .active
            .iter()
            .position(|a| a.id == id)
            .ok_or_else(|| format!("Não há uma captura aberta com o id {id}."))?;
        let active = self.active.remove(index);
        let device = sources.device;
        let since = active.arrival;
        let offset = sources.clock_offset();
        let to = (sources.now - offset).max(active.from);
        let earliest = active.from - LATE_MS;

        let requests = sources
            .network
            .iter()
            .filter(|e| e.device_id == device.id)
            .filter(|e| e.started_arrival.max(e.ended_arrival) > Some(since))
            .filter(|e| e.ended_at.unwrap_or(e.started_at) >= earliest)
            .collect();
        let logs = sources
            .logs
            .iter(&device.id)
            .filter(|e| e.arrival > since && e.time >= earliest)
            .collect();
        let samples = sources
            .performance
            .iter(&device.id)
            .filter(|s| s.arrival > since)
            .collect();
        let links = self.links_where(&device.id, offset, |link| link.arrival > since);
        let loss = Loss {
            events: device.dropped.saturating_sub(active.dropped),
            log_lines: device.logs_dropped.saturating_sub(active.logs_dropped),
            evicted_requests: sources.network.lost_since(&device.id, since),
            evicted_logs: sources.logs.lost_since(&device.id, since),
        };
        Ok(self.freeze(Evidence {
            id: active.id,
            origin: Origin::Planned {
                label: active.label,
            },
            device,
            from: active.from,
            to,
            requests,
            logs,
            samples,
            links,
            loss,
        }))
    }

    /// Relatório em volta do último erro do aparelho.
    pub fn around_last_error(&mut self, sources: Sources) -> Result<&Report, String> {
        let everything = self.window(sources, Origin::LastError, f64::NEG_INFINITY, f64::INFINITY);
        let anchor = last_episode(&facts::errors(&everything))
            .ok_or("Nenhum erro deste aparelho está na memória.")?;
        let evidence = self.window(
            sources,
            Origin::LastError,
            anchor - BEFORE_ERROR_MS,
            anchor + AFTER_ERROR_MS,
        );
        Ok(self.freeze_new(evidence))
    }

    /// Relatório dos últimos minutos, até agora.
    pub fn last_minutes(&mut self, sources: Sources, minutes: u32) -> Result<&Report, String> {
        if minutes == 0 {
            return Err("Informe pelo menos 1 minuto.".into());
        }
        let to = sources.now - sources.clock_offset();
        let from = to - f64::from(minutes) * 60_000.0;
        // Sem limite no fim: o relógio estimado pode estar um pouco atrasado.
        let mut evidence = self.window(
            sources,
            Origin::LastMinutes { minutes },
            from,
            f64::INFINITY,
        );
        evidence.to = to;
        Ok(self.freeze_new(evidence))
    }

    /// Trecho entre dois horários do aparelho. O id é dado ao congelar.
    fn window<'a>(&self, sources: Sources<'a>, origin: Origin, from: f64, to: f64) -> Evidence<'a> {
        let device = sources.device;
        let inside = |time: f64| time >= from && time <= to;
        let of_device = || sources.network.iter().filter(|e| e.device_id == device.id);
        // Só falta algo se o que restou na memória começa depois do trecho.
        let starts_late = |oldest: Option<f64>| oldest.is_none_or(|time| time > from);
        let offset = sources.clock_offset();
        Evidence {
            id: String::new(),
            origin,
            device,
            from,
            to,
            requests: of_device()
                .filter(|e| inside(e.started_at) || e.ended_at.is_some_and(inside))
                .collect(),
            logs: sources
                .logs
                .iter(&device.id)
                .filter(|e| inside(e.time))
                .collect(),
            samples: sources
                .performance
                .iter(&device.id)
                .filter(|s| inside(s.time))
                .collect(),
            links: self.links_where(&device.id, offset, |link| inside(link.time - offset)),
            loss: Loss {
                events: device.dropped,
                log_lines: device.logs_dropped,
                evicted_requests: sources.network.lost_since(&device.id, 0)
                    && starts_late(of_device().next().map(|e| e.started_at)),
                evicted_logs: sources.logs.lost_since(&device.id, 0)
                    && starts_late(sources.logs.iter(&device.id).next().map(|e| e.time)),
            },
        }
    }

    /// Mudanças de conexão escolhidas, já no relógio do aparelho.
    fn links_where(
        &self,
        device_id: &str,
        offset: f64,
        chosen: impl Fn(&Link) -> bool,
    ) -> Vec<Link> {
        self.links
            .get(device_id)
            .into_iter()
            .flatten()
            .filter(|link| chosen(link))
            .map(|link| Link {
                time: link.time - offset,
                ..link.clone()
            })
            .collect()
    }

    fn new_id(&mut self) -> String {
        self.next_id += 1;
        format!("c{}", self.next_id)
    }

    fn freeze_new(&mut self, mut evidence: Evidence) -> &Report {
        evidence.id = self.new_id();
        self.freeze(evidence)
    }

    fn freeze(&mut self, mut evidence: Evidence) -> &Report {
        evidence.requests.sort_by(|a, b| {
            let time = |e: &network::Entry| e.ended_at.unwrap_or(e.started_at);
            time(a).total_cmp(&time(b))
        });
        evidence.logs.sort_by(|a, b| a.time.total_cmp(&b.time));
        if self.reports.len() == MAX_REPORTS {
            self.reports.pop_front();
        }
        self.reports.push_back(report::build(&evidence));
        self.reports.back().expect("acabou de entrar")
    }
}

/// Horário do erro principal do episódio mais recente. O ruído do sistema só conta se não
/// houver outro erro.
fn last_episode(errors: &[ErrorFact]) -> Option<f64> {
    let latest = |errors: &mut dyn Iterator<Item = &ErrorFact>| {
        errors.map(|e| e.last_time).max_by(f64::total_cmp)
    };
    let newest = latest(&mut errors.iter().filter(|e| e.kind != ErrorKind::Log))
        .or_else(|| latest(&mut errors.iter()))?;
    errors
        .iter()
        .find(|e| e.last_time >= newest - EPISODE_MS)
        .map(|e| e.last_time)
}
