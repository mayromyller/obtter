//! Séries de métricas por dispositivo e o que mudou desde o último envio à interface.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};

use serde::Serialize;

use crate::protocol::PerformanceSample;

/// Cerca de 5 min a uma amostra por segundo.
pub const CAPACITY: usize = 300;
/// Sem amostra por mais tempo que isto, a seguinte começa um trecho novo.
pub const GAP_MS: f64 = 2500.0;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    /// Chegada ao desktop, em ms desde a época. O `time` do aparelho vem do JS
    /// e se agrupa quando a thread trava; a chegada não.
    pub at: f64,
    pub time: f64,
    pub interval: Option<f64>,
    /// Faltaram amostras antes desta.
    pub gap: bool,
    pub ui_fps: Option<f64>,
    pub js_fps: Option<f64>,
    pub refresh_rate: Option<f64>,
    pub memory: Option<f64>,
    pub cpu: Option<f64>,
    /// Ordem global de chegada.
    #[serde(skip)]
    pub arrival: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceSamples {
    pub device_id: String,
    pub samples: Vec<Sample>,
}

/// Lote para a interface. `cleared` é aplicado antes de `appended`.
#[derive(Debug, Serialize)]
pub struct Batch {
    pub cleared: Vec<String>,
    pub appended: Vec<DeviceSamples>,
}

#[derive(Default)]
pub struct Store {
    series: HashMap<String, VecDeque<Sample>>,
    appended: BTreeMap<String, Vec<Sample>>,
    cleared: BTreeSet<String>,
}

/// Contagens, taxas e bytes nunca são negativos nem infinitos.
fn valid(value: Option<f64>) -> Option<f64> {
    value.filter(|v| v.is_finite() && *v >= 0.0)
}

impl Store {
    pub fn push(&mut self, device_id: &str, event: PerformanceSample, at: f64, arrival: u64) {
        let series = self.series.entry(device_id.to_string()).or_default();
        let interval = valid(event.interval);
        let gap = series.back().is_some_and(|last| at - last.at > GAP_MS)
            || interval.is_some_and(|i| i > GAP_MS);
        let sample = Sample {
            at,
            time: if event.time.is_finite() {
                event.time
            } else {
                0.0
            },
            interval,
            gap,
            ui_fps: valid(event.ui_fps),
            js_fps: valid(event.js_fps),
            refresh_rate: valid(event.refresh_rate).filter(|hz| *hz > 0.0),
            memory: valid(event.memory),
            cpu: valid(event.cpu),
            arrival,
        };
        series.push_back(sample.clone());
        if series.len() > CAPACITY {
            series.pop_front();
        }
        let pending = self.appended.entry(device_id.to_string()).or_default();
        pending.push(sample);
        if pending.len() > CAPACITY {
            pending.remove(0);
        }
    }

    /// Em ordem de chegada. Só lê: não altera o que a interface recebe.
    pub fn iter(&self, device_id: &str) -> impl DoubleEndedIterator<Item = &Sample> {
        self.series.get(device_id).into_iter().flatten()
    }

    #[cfg(test)]
    pub fn samples(&self, device_id: &str) -> Vec<Sample> {
        self.series
            .get(device_id)
            .map(|s| s.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// `None` apaga todos os dispositivos.
    pub fn clear(&mut self, device_id: Option<&str>) {
        let ids: Vec<String> = match device_id {
            Some(id) => vec![id.to_string()],
            None => self.series.keys().cloned().collect(),
        };
        for id in ids {
            self.series.remove(&id);
            self.appended.remove(&id);
            self.cleared.insert(id);
        }
    }

    pub fn has_changes(&self) -> bool {
        !self.appended.is_empty() || !self.cleared.is_empty()
    }

    pub fn take_changes(&mut self) -> Batch {
        Batch {
            cleared: std::mem::take(&mut self.cleared).into_iter().collect(),
            appended: std::mem::take(&mut self.appended)
                .into_iter()
                .map(|(device_id, samples)| DeviceSamples { device_id, samples })
                .collect(),
        }
    }

    /// Tudo o que existe, para substituir o estado da interface.
    pub fn snapshot(&mut self) -> Batch {
        self.appended.clear();
        self.cleared.clear();
        let mut appended: Vec<DeviceSamples> = self
            .series
            .iter()
            .map(|(device_id, samples)| DeviceSamples {
                device_id: device_id.clone(),
                samples: samples.iter().cloned().collect(),
            })
            .collect();
        appended.sort_by(|a, b| a.device_id.cmp(&b.device_id));
        Batch {
            cleared: Vec::new(),
            appended,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(ui_fps: f64) -> PerformanceSample {
        PerformanceSample {
            time: 1.0,
            interval: Some(1000.0),
            ui_fps: Some(ui_fps),
            js_fps: Some(60.0),
            refresh_rate: Some(60.0),
            memory: Some(100.0),
            cpu: Some(10.0),
        }
    }

    #[test]
    fn keeps_the_most_recent_samples() {
        let mut store = Store::default();
        for i in 0..CAPACITY + 20 {
            store.push("a", sample(i as f64), i as f64 * 1000.0, 1);
        }
        let samples = store.samples("a");
        assert_eq!(samples.len(), CAPACITY);
        assert_eq!(samples[0].ui_fps, Some(20.0));
        assert_eq!(store.take_changes().appended[0].samples.len(), CAPACITY);
    }

    #[test]
    fn devices_have_separate_series() {
        let mut store = Store::default();
        store.push("a", sample(60.0), 0.0, 1);
        store.push("b", sample(30.0), 0.0, 1);
        store.push("a", sample(59.0), 1000.0, 1);
        assert_eq!(store.samples("a").len(), 2);
        assert_eq!(store.samples("b")[0].ui_fps, Some(30.0));

        store.clear(Some("a"));
        assert!(store.samples("a").is_empty());
        assert_eq!(store.samples("b").len(), 1);
        let batch = store.take_changes();
        assert_eq!(batch.cleared, vec!["a".to_string()]);
        // As amostras de `a` ainda não enviadas somem junto.
        assert_eq!(batch.appended.len(), 1);
        assert_eq!(batch.appended[0].device_id, "b");
    }

    #[test]
    fn marks_a_gap_by_arrival_or_by_a_long_window() {
        let mut store = Store::default();
        store.push("a", sample(60.0), 0.0, 1);
        store.push("a", sample(60.0), 1000.0, 1);
        store.push("a", sample(60.0), 4000.0, 1);
        let frozen = PerformanceSample {
            interval: Some(5200.0),
            ..sample(60.0)
        };
        store.push("a", frozen, 5000.0, 1);
        let gaps: Vec<bool> = store.samples("a").iter().map(|s| s.gap).collect();
        assert_eq!(gaps, [false, false, true, true]);
    }

    #[test]
    fn drops_invalid_fields_and_keeps_the_rest() {
        let mut store = Store::default();
        let event = PerformanceSample {
            time: f64::NAN,
            interval: Some(-1.0),
            ui_fps: Some(f64::INFINITY),
            js_fps: Some(-3.0),
            refresh_rate: Some(0.0),
            memory: Some(f64::NAN),
            cpu: Some(180.0),
        };
        store.push("a", event, 0.0, 1);
        let s = &store.samples("a")[0];
        assert_eq!(s.time, 0.0);
        assert_eq!(
            (s.interval, s.ui_fps, s.js_fps, s.refresh_rate, s.memory),
            (None, None, None, None, None)
        );
        // Várias threads somam mais de um núcleo.
        assert_eq!(s.cpu, Some(180.0));
    }

    #[test]
    fn snapshot_resets_pending_changes() {
        let mut store = Store::default();
        store.push("b", sample(60.0), 0.0, 1);
        store.push("a", sample(60.0), 0.0, 1);
        store.clear(Some("c"));
        let snapshot = store.snapshot();
        assert_eq!(
            snapshot
                .appended
                .iter()
                .map(|d| d.device_id.as_str())
                .collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert!(!store.has_changes());
    }
}
