//! Logs nativos por dispositivo. Cada um tem os próprios limites, para um app barulhento
//! não apagar os logs de outro. Uma entrada nunca muda depois de chegar.

use std::collections::{HashMap, HashSet, VecDeque};

use serde::Serialize;

use crate::protocol::LogLine;
use crate::text::{strip_ansi, truncate};

/// O SDK já limita a mensagem; o desktop não depende disso.
pub const MAX_MESSAGE: usize = 32 * 1024;
const MAX_TAG: usize = 256;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Por dispositivo.
    pub entries: usize,
    /// Por dispositivo, somando tag e mensagem.
    pub bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            entries: 10_000,
            bytes: 10 << 20,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Verbose,
    Debug,
    Info,
    Warn,
    Error,
    Fatal,
}

impl std::str::FromStr for Level {
    type Err = String;

    /// Aceita os nomes do protocolo e as letras do logcat.
    fn from_str(text: &str) -> Result<Self, String> {
        match text.trim().to_ascii_lowercase().as_str() {
            "verbose" | "v" => Ok(Self::Verbose),
            "debug" | "d" => Ok(Self::Debug),
            "info" | "i" => Ok(Self::Info),
            "warn" | "warning" | "w" => Ok(Self::Warn),
            "error" | "e" => Ok(Self::Error),
            "fatal" | "assert" | "f" | "a" => Ok(Self::Fatal),
            _ => Err(format!(
                "Nível inválido: \"{text}\". Use verbose, debug, info, warn, error ou fatal."
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub seq: u64,
    pub device_id: String,
    /// Relógio do aparelho, em ms. Sem um valor válido do SDK, a hora de chegada.
    pub time: f64,
    pub level: Level,
    pub tag: String,
    pub message: String,
    pub pid: Option<u32>,
    pub tid: Option<u32>,
    pub truncated: bool,
    /// Do buffer de crash: escrita pelo processo anterior do app.
    pub previous_run: bool,
    /// Ordem global de chegada; a mesma para todo o lote.
    #[serde(skip)]
    pub arrival: u64,
}

impl Entry {
    fn size(&self) -> usize {
        self.tag.len() + self.message.len()
    }
}

#[derive(Default)]
struct Series {
    entries: VecDeque<Entry>,
    bytes: usize,
}

#[derive(Default)]
pub struct Store {
    limits: Limits,
    devices: HashMap<String, Series>,
    next_seq: u64,
    /// Maior `seq` que a interface já recebeu.
    sent_through: u64,
    /// Ainda não enviadas, em ordem de `seq`.
    appended: Vec<Entry>,
    /// Já enviadas e depois descartadas ou apagadas.
    removed: Vec<u64>,
    /// Chegada mais recente entre as entradas já descartadas de cada dispositivo.
    lost_through: HashMap<String, u64>,
}

impl Store {
    #[cfg(test)]
    pub fn with_limits(limits: Limits) -> Self {
        Self {
            limits,
            ..Default::default()
        }
    }

    #[cfg(test)]
    pub fn entries(&self, device_id: &str) -> Vec<&Entry> {
        self.devices
            .get(device_id)
            .map(|s| s.entries.iter().collect())
            .unwrap_or_default()
    }

    /// Em ordem de `seq`. Só lê: não altera o que a interface recebe.
    pub fn iter(&self, device_id: &str) -> impl DoubleEndedIterator<Item = &Entry> {
        self.devices
            .get(device_id)
            .into_iter()
            .flat_map(|series| series.entries.iter())
    }

    /// Se alguma entrada do dispositivo que chegou depois de `arrival` já foi descartada.
    pub fn lost_since(&self, device_id: &str, arrival: u64) -> bool {
        self.lost_through
            .get(device_id)
            .is_some_and(|last| *last > arrival)
    }

    pub fn push(&mut self, device_id: &str, lines: Vec<LogLine>, now: f64, arrival: u64) {
        if lines.is_empty() {
            return;
        }
        let series = self.devices.entry(device_id.to_string()).or_default();
        for line in lines {
            self.next_seq += 1;
            let entry = normalize(self.next_seq, device_id, line, now, arrival);
            series.bytes += entry.size();
            series.entries.push_back(entry.clone());
            self.appended.push(entry);
        }
        let mut evicted = Vec::new();
        let mut lost = 0;
        while series.entries.len() > self.limits.entries
            || (series.bytes > self.limits.bytes && series.entries.len() > 1)
        {
            let Some(old) = series.entries.pop_front() else {
                break;
            };
            series.bytes -= old.size();
            lost = old.arrival;
            evicted.push(old.seq);
        }
        self.mark_lost(device_id, lost);
        self.forget(evicted);
    }

    /// Apaga tudo, ou só as entradas de um dispositivo.
    pub fn clear(&mut self, device_id: Option<&str>) {
        let ids: Vec<String> = match device_id {
            Some(id) => vec![id.to_string()],
            None => self.devices.keys().cloned().collect(),
        };
        let mut seqs = Vec::new();
        for id in ids {
            if let Some(series) = self.devices.remove(&id) {
                seqs.extend(series.entries.iter().map(|e| e.seq));
                self.mark_lost(&id, series.entries.back().map_or(0, |e| e.arrival));
            }
        }
        self.forget(seqs);
    }

    fn mark_lost(&mut self, device_id: &str, arrival: u64) {
        if arrival > 0 {
            self.lost_through.insert(device_id.to_string(), arrival);
        }
    }

    /// O que a interface ainda não viu sai da fila de envio; o resto vai em `removed`.
    fn forget(&mut self, seqs: Vec<u64>) {
        let mut pending = HashSet::new();
        for seq in seqs {
            if seq > self.sent_through {
                pending.insert(seq);
            } else {
                self.removed.push(seq);
            }
        }
        if !pending.is_empty() {
            self.appended.retain(|e| !pending.contains(&e.seq));
        }
    }

    pub fn has_changes(&self) -> bool {
        !self.appended.is_empty() || !self.removed.is_empty()
    }

    /// Retorna `(novas, removidas)` em ordem e zera o acumulado.
    pub fn take_changes(&mut self) -> (Vec<Entry>, Vec<u64>) {
        self.sent_through = self.next_seq;
        let mut removed = std::mem::take(&mut self.removed);
        removed.sort_unstable();
        (std::mem::take(&mut self.appended), removed)
    }

    /// Tudo o que existe, em ordem de chegada, para substituir o estado da interface.
    pub fn snapshot(&mut self) -> Vec<Entry> {
        self.sent_through = self.next_seq;
        self.appended.clear();
        self.removed.clear();
        let mut all: Vec<Entry> = self
            .devices
            .values()
            .flat_map(|s| s.entries.iter().cloned())
            .collect();
        all.sort_unstable_by_key(|e| e.seq);
        all
    }
}

fn normalize(seq: u64, device_id: &str, line: LogLine, now: f64, arrival: u64) -> Entry {
    let time = line
        .time
        .filter(|t| t.is_finite() && *t > 0.0)
        .unwrap_or(now);
    let (message, cut) = truncate(strip_ansi(line.message), MAX_MESSAGE);
    let (tag, _) = truncate(strip_ansi(line.tag.trim().to_string()), MAX_TAG);
    Entry {
        seq,
        device_id: device_id.to_string(),
        time,
        // Um nível desconhecido não descarta a entrada.
        level: line.level.parse().unwrap_or(Level::Info),
        tag,
        message,
        pid: line.pid,
        tid: line.tid,
        truncated: line.truncated || cut,
        previous_run: line.previous_run,
        arrival,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(message: &str) -> LogLine {
        LogLine {
            time: Some(1000.0),
            level: "info".into(),
            tag: "Tag".into(),
            message: message.into(),
            ..Default::default()
        }
    }

    fn messages(store: &Store, device: &str) -> Vec<String> {
        store
            .entries(device)
            .iter()
            .map(|e| e.message.clone())
            .collect()
    }

    #[test]
    fn a_noisy_device_does_not_evict_another() {
        let mut store = Store::with_limits(Limits {
            entries: 3,
            ..Default::default()
        });
        store.push("b", vec![line("b0")], 0.0, 1);
        store.push(
            "a",
            (0..5).map(|i| line(&format!("a{i}"))).collect(),
            0.0,
            1,
        );
        assert_eq!(messages(&store, "a"), ["a2", "a3", "a4"]);
        assert_eq!(messages(&store, "b"), ["b0"]);
        assert!(store.lost_since("a", 0) && !store.lost_since("a", 1));
        assert!(!store.lost_since("b", 0));
    }

    #[test]
    fn evicts_by_bytes_and_keeps_the_count_right() {
        let mut store = Store::with_limits(Limits {
            bytes: 100,
            ..Default::default()
        });
        let big = "x".repeat(40);
        store.push("a", vec![line(&big), line(&big), line(&big)], 0.0, 1);
        let series = &store.devices["a"];
        assert_eq!(series.entries.len(), 2);
        assert_eq!(
            series.bytes,
            series.entries.iter().map(Entry::size).sum::<usize>()
        );
    }

    #[test]
    fn normalizes_what_arrives() {
        let mut store = Store::default();
        let long = "á".repeat(MAX_MESSAGE);
        store.push(
            "a",
            vec![
                LogLine {
                    level: "W".into(),
                    tag: " \u{1b}[32mOkHttp\u{1b}[0m ".into(),
                    message: "\u{1b}[31mfalhou\u{1b}[0m".into(),
                    ..line("")
                },
                LogLine {
                    level: "trace".into(),
                    time: None,
                    ..line(&long)
                },
                LogLine {
                    level: "assert".into(),
                    time: Some(f64::NAN),
                    previous_run: true,
                    ..line("crash")
                },
                LogLine {
                    time: Some(-5.0),
                    ..line("hora negativa")
                },
            ],
            42.0,
            1,
        );
        let entries = store.entries("a");
        assert_eq!(
            (
                entries[0].level,
                entries[0].tag.as_str(),
                entries[0].message.as_str()
            ),
            (Level::Warn, "OkHttp", "falhou")
        );
        assert_eq!(entries[0].time, 1000.0);
        assert_eq!(entries[1].level, Level::Info);
        assert!(entries[1].truncated);
        assert_eq!(entries[1].message.len(), MAX_MESSAGE);
        assert_eq!(entries[1].time, 42.0);
        assert_eq!((entries[2].level, entries[2].time), (Level::Fatal, 42.0));
        assert!(entries[2].previous_run);
        assert_eq!(entries[3].time, 42.0);
    }

    #[test]
    fn reports_only_what_the_interface_has_seen() {
        let mut store = Store::with_limits(Limits {
            entries: 2,
            ..Default::default()
        });
        // A primeira sai antes de qualquer envio: nem chega à interface.
        store.push("a", vec![line("1"), line("2"), line("3")], 0.0, 1);
        let (appended, removed) = store.take_changes();
        assert_eq!(appended.iter().map(|e| e.seq).collect::<Vec<_>>(), [2, 3]);
        assert!(removed.is_empty());
        assert!(!store.has_changes());

        store.push("a", vec![line("4")], 0.0, 1);
        let (appended, removed) = store.take_changes();
        assert_eq!(appended[0].seq, 4);
        assert_eq!(removed, [2]);
    }

    #[test]
    fn clear_can_target_one_device() {
        let mut store = Store::default();
        store.push("a", vec![line("a1")], 0.0, 1);
        store.push("b", vec![line("b1")], 0.0, 1);
        store.take_changes();
        store.push("a", vec![line("a2")], 0.0, 1);
        store.clear(Some("a"));
        let (appended, removed) = store.take_changes();
        assert!(appended.is_empty());
        assert_eq!(removed, [1]);
        assert!(store.entries("a").is_empty());
        assert_eq!(messages(&store, "b"), ["b1"]);
    }

    #[test]
    fn snapshot_orders_by_arrival_and_resets_pending_changes() {
        let mut store = Store::default();
        store.push("b", vec![line("1")], 0.0, 1);
        store.push("a", vec![line("2")], 0.0, 1);
        store.push("b", vec![line("3")], 0.0, 1);
        let seqs: Vec<u64> = store.snapshot().iter().map(|e| e.seq).collect();
        assert_eq!(seqs, [1, 2, 3]);
        assert!(!store.has_changes());
    }
}
