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

    /// Aparelho, início e fim de uma captura, no relógio do aparelho. Sem fim, está aberta.
    /// O início tem a mesma folga do relatório.
    pub fn span(&self, id: &str) -> Option<(&str, f64, Option<f64>)> {
        let open = self.active.iter().find(|a| a.id == id);
        open.map(|a| (a.device_id.as_str(), a.from - LATE_MS, None))
            .or_else(|| {
                let report = self.report(id)?;
                let late = match report.origin {
                    Origin::Planned { .. } => LATE_MS,
                    _ => 0.0,
                };
                Some((&report.device_id, report.from - late, Some(report.to)))
            })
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

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;
    use crate::core::Core;

    const CONN: u64 = 1;

    /// Em ms inteiros, para as contas dos testes serem exatas.
    fn host_now() -> f64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as f64
    }

    fn send(core: &mut Core, message: Value) {
        assert_eq!(core.handle_message(CONN, &message.to_string()), None);
    }

    fn hello(core: &mut Core, session: &str) {
        send(
            core,
            json!({ "type": "hello", "protocol": 1, "app": { "name": "Loja" },
                "device": { "id": session, "name": "Pixel", "platform": "android" } }),
        );
    }

    fn request(core: &mut Core, id: &str, time: f64) {
        send(
            core,
            json!({ "type": "network.request", "id": id, "method": "GET",
                "url": format!("https://api.test/{id}"), "time": time }),
        );
    }

    fn response(core: &mut Core, id: &str, time: f64, status: u16) {
        send(
            core,
            json!({ "type": "network.response", "id": id, "method": "GET", "duration": 1,
                "url": format!("https://api.test/{id}"), "time": time, "status": status }),
        );
    }

    fn log(core: &mut Core, time: f64, level: &str, tag: &str, message: &str) {
        send(
            core,
            json!({ "type": "native.logs", "entries": [
                { "time": time, "level": level, "tag": tag, "message": message }] }),
        );
    }

    fn js_error(core: &mut Core, time: f64, message: &str) {
        log(core, time, "error", facts::JS_TAG, message);
    }

    fn titles(report: &Report) -> Vec<&str> {
        report.errors.iter().map(|e| e.title.as_str()).collect()
    }

    #[test]
    fn reading_does_not_change_what_the_interface_receives() {
        let now = host_now();
        let run = |read: bool| {
            let mut core = Core::default();
            hello(&mut core, "s1");
            request(&mut core, "1", now);
            let first = serde_json::to_value(core.flush()).unwrap();
            request(&mut core, "2", now + 1.0);
            response(&mut core, "1", now + 2.0, 500);
            js_error(&mut core, now + 3.0, "[Error: x]");
            if read {
                let id = core.start_capture(None, None).unwrap();
                core.report_last_error(None).unwrap();
                core.report_last_minutes(None, 5).unwrap();
                core.capture_report(&id).unwrap();
            }
            (first, serde_json::to_value(core.flush()).unwrap())
        };
        let untouched = run(false);
        assert_eq!(run(true), untouched);
        assert_eq!(
            untouched.1["network"]["upserted"].as_array().unwrap().len(),
            2
        );
        assert_eq!(untouched.1["logs"]["upserted"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn a_planned_capture_holds_what_happened_between_start_and_end() {
        let mut core = Core::default();
        let now = host_now();
        hello(&mut core, "s1");
        request(&mut core, "antes", now - 500.0);
        response(&mut core, "antes", now - 400.0, 500);
        request(&mut core, "atravessa", now - 300.0);
        js_error(&mut core, now - 200.0, "[Error: antes]");

        let id = core.start_capture(None, Some("pagar".into())).unwrap();
        response(&mut core, "atravessa", now + 100.0, 500);
        js_error(&mut core, now + 200.0, "[Error: durante]");
        // Chegam só agora, mas são de bem antes: fila sem conexão e queda anterior do app.
        response(&mut core, "atrasada", now - 60_000.0, 500);
        send(
            &mut core,
            json!({ "type": "native.logs", "entries": [{ "time": now - 60_000.0, "level": "error",
                "tag": "AndroidRuntime", "message": "FATAL EXCEPTION: main\nqueda antiga",
                "previousRun": true }] }),
        );

        let report = core.capture_report(&id).unwrap().clone();
        assert_eq!(titles(&report), ["Error: durante", "GET /atravessa → 500"]);
        assert_eq!(
            report.origin,
            Origin::Planned {
                label: Some("pagar".into())
            }
        );

        // Congelado: nem eventos novos nem limpar a memória o alteram.
        js_error(&mut core, now + 300.0, "[Error: depois]");
        core.clear_network(None);
        core.clear_logs(None);
        assert_eq!(core.capture_report(&id).unwrap(), &report);
    }

    #[test]
    fn one_planned_capture_per_device_at_a_time() {
        let mut core = Core::default();
        assert!(core.start_capture(None, None).is_err());
        hello(&mut core, "s1");
        let id = core.start_capture(None, None).unwrap();
        assert!(core.start_capture(None, None).unwrap_err().contains(&id));
        core.capture_report(&id).unwrap();
        assert!(core.start_capture(None, None).is_ok());
        assert!(core.capture_report("c99").is_err());
    }

    #[test]
    fn the_last_error_ignores_system_noise_and_old_errors() {
        let mut core = Core::default();
        let now = host_now();
        hello(&mut core, "s1");
        assert!(core.report_last_error(None).is_err());
        js_error(&mut core, now - 600_000.0, "[Error: antigo]");
        request(&mut core, "longe", now - 200_000.0);
        response(&mut core, "longe", now - 199_000.0, 200);
        request(&mut core, "perto", now - 101_000.0);
        response(&mut core, "perto", now - 100_100.0, 422);
        js_error(&mut core, now - 100_000.0, "[TypeError: x]");
        log(
            &mut core,
            now - 10_000.0,
            "error",
            "IPCThreadState",
            "ruído",
        );

        let report = core.report_last_error(None).unwrap();
        assert_eq!(titles(report), ["TypeError: x", "GET /perto → 422"]);
        assert_eq!(report.from, now - 160_000.0);
    }

    #[test]
    fn the_last_minutes_follow_the_device_clock() {
        let mut core = Core::default();
        // O aparelho está uma hora atrasado.
        let device_now = host_now() - 3_600_000.0;
        hello(&mut core, "s1");
        send(
            &mut core,
            json!({ "type": "performance.sample", "time": device_now, "jsFps": 60 }),
        );
        js_error(&mut core, device_now - 30_000.0, "[Error: recente]");
        js_error(&mut core, device_now - 300_000.0, "[Error: antigo]");
        assert_eq!(
            titles(core.report_last_minutes(None, 1).unwrap()),
            ["Error: recente"]
        );
        assert_eq!(core.report_last_minutes(None, 10).unwrap().errors.len(), 2);
        assert!(core.report_last_minutes(None, 0).is_err());
    }

    #[test]
    fn reports_what_was_lost_and_keeps_only_recent_reports() {
        let mut core = Core::default();
        let now = host_now();
        hello(&mut core, "s1");
        send(&mut core, json!({ "type": "dropped", "count": 3 }));
        let id = core.start_capture(None, None).unwrap();
        assert!(!core.capture_report(&id).unwrap().loss.any());

        let lossy = core.start_capture(None, None).unwrap();
        send(&mut core, json!({ "type": "dropped", "count": 2 }));
        request(&mut core, "1", now);
        core.clear_network(None);
        let loss = core.capture_report(&lossy).unwrap().loss.clone();
        assert_eq!((loss.events, loss.evicted_requests), (2, true));
        assert!(!loss.evicted_logs);

        for _ in 0..MAX_REPORTS {
            core.report_last_minutes(None, 1).unwrap();
        }
        assert_eq!(core.captures().reports().count(), MAX_REPORTS);
        assert!(core.capture_report(&lossy).is_err());
    }

    /// Do primeiro relato à prova da correção, só com mensagens do protocolo.
    #[test]
    fn proves_a_fix_only_when_the_flow_ran_again() {
        let mut core = Core::default();
        let now = host_now();
        hello(&mut core, "s1");
        send(
            &mut core,
            json!({ "type": "native.logs.status", "capturing": true }),
        );
        let capture = |core: &mut Core, at: f64, run: &dyn Fn(&mut Core, f64)| {
            let id = core.start_capture(None, None).unwrap();
            run(core, at);
            core.capture_report(&id).unwrap().clone()
        };
        let before = capture(&mut core, now, &|core, at| {
            request(core, &format!("orders/{at}"), at);
            response(core, &format!("orders/{at}"), at + 50.0, 200);
            js_error(core, at + 100.0, "[TypeError: x]");
        });
        let idle = capture(&mut core, now + 1_000.0, &|_, _| {});
        let unfinished = capture(&mut core, now + 2_000.0, &|core, at| {
            request(core, &format!("orders/{at}"), at);
        });
        let same = capture(&mut core, now + 3_000.0, &|core, at| {
            request(core, &format!("orders/{at}"), at);
            response(core, &format!("orders/{at}"), at + 50.0, 200);
            js_error(core, at + 100.0, "[TypeError: x]");
        });
        let fixed = capture(&mut core, now + 4_000.0, &|core, at| {
            request(core, &format!("orders/{at}"), at);
            response(core, &format!("orders/{at}"), at + 50.0, 200);
        });

        let mut outcome = |after: &Report| {
            core.compare_captures(&before.id, &after.id)
                .unwrap()
                .outcome
        };
        assert_eq!(outcome(&idle), compare::Outcome::NotRepeated);
        // A mesma requisição, mas sem resposta: o fluxo não chegou ao fim.
        assert_eq!(outcome(&unfinished), compare::Outcome::NotRepeated);
        assert_eq!(outcome(&same), compare::Outcome::Persists);
        assert_eq!(outcome(&fixed), compare::Outcome::Gone);

        let text = report::render(&before);
        assert!(text.contains("1. [Erro de JS] TypeError: x"), "{text}");
        assert!(text.contains("terminou 50 ms antes do erro"), "{text}");
    }
}
