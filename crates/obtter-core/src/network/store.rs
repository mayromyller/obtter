//! Correlação de request/response, estados e limites de memória.

use std::collections::{HashMap, VecDeque};

use serde::Serialize;

use crate::protocol::{Body, FailureReason, FormField, Headers, NetworkEvent};
use crate::text::truncate;

const MAX_URL: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Request,
    Response,
    Error,
}

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub entries: usize,
    pub bytes: usize,
    pub body: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            entries: 1000,
            bytes: 100 << 20,
            body: 2 << 20,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Pending,
    Completed,
    Failed,
    Interrupted,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub seq: u64,
    pub device_id: String,
    pub request_id: String,
    pub method: String,
    pub url: String,
    pub state: State,
    pub status: Option<u16>,
    /// Preenchido quando `state` é `failed`.
    pub failure: Option<FailureReason>,
    pub duration: Option<f64>,
    pub started_at: f64,
    pub ended_at: Option<f64>,
    /// Ordem global de chegada do início e do fim. Início ausente: só a resposta chegou.
    #[serde(skip)]
    pub started_arrival: Option<u64>,
    #[serde(skip)]
    pub ended_arrival: Option<u64>,
    pub request_headers: Headers,
    pub request_body: Option<Body>,
    pub response_headers: Headers,
    pub response_body: Option<Body>,
}

/// O que a tabela precisa; headers e bodies são buscados sob demanda.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub seq: u64,
    pub device_id: String,
    pub method: String,
    pub url: String,
    pub state: State,
    pub status: Option<u16>,
    pub failure: Option<FailureReason>,
    pub duration: Option<f64>,
    pub started_at: f64,
}

impl Entry {
    pub fn summary(&self) -> Summary {
        Summary {
            seq: self.seq,
            device_id: self.device_id.clone(),
            method: self.method.clone(),
            url: self.url.clone(),
            state: self.state,
            status: self.status,
            failure: self.failure,
            duration: self.duration,
            started_at: self.started_at,
        }
    }

    fn size(&self) -> usize {
        let headers = |h: &Headers| h.iter().map(|(k, v)| k.len() + v.len()).sum::<usize>();
        let body = |b: &Option<Body>| b.as_ref().map_or(0, body_size);
        self.url.len()
            + self.method.len()
            + headers(&self.request_headers)
            + headers(&self.response_headers)
            + body(&self.request_body)
            + body(&self.response_body)
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Changes {
    pub upserted: Option<u64>,
    pub removed: Vec<u64>,
}

type Key = (String, String);

#[derive(Default)]
pub struct Store {
    limits: Limits,
    /// Ordenada por `seq`.
    entries: VecDeque<Entry>,
    keys: HashMap<Key, u64>,
    next_seq: u64,
    bytes: usize,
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

    pub fn get(&self, seq: u64) -> Option<&Entry> {
        let index = self.entries.binary_search_by_key(&seq, |e| e.seq).ok()?;
        self.entries.get(index)
    }

    /// Em ordem de `seq`. Só lê: não altera o que a interface recebe.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        self.entries.iter()
    }

    /// Se alguma entrada do dispositivo que chegou depois de `arrival` já foi descartada.
    pub fn lost_since(&self, device_id: &str, arrival: u64) -> bool {
        self.lost_through
            .get(device_id)
            .is_some_and(|last| *last > arrival)
    }

    fn forget(&mut self, entry: &Entry) {
        self.bytes -= entry.size();
        self.keys
            .remove(&(entry.device_id.clone(), entry.request_id.clone()));
        let arrival = entry.ended_arrival.or(entry.started_arrival).unwrap_or(0);
        let last = self
            .lost_through
            .entry(entry.device_id.clone())
            .or_default();
        *last = arrival.max(*last);
    }

    pub fn summaries(&self) -> Vec<Summary> {
        self.entries.iter().map(Entry::summary).collect()
    }

    pub fn apply(
        &mut self,
        device_id: &str,
        stage: Stage,
        event: NetworkEvent,
        arrival: u64,
    ) -> Changes {
        let key = (device_id.to_string(), event.id.clone());
        let existing = self
            .keys
            .get(&key)
            .and_then(|seq| self.entries.binary_search_by_key(seq, |e| e.seq).ok());

        let index = match existing {
            Some(index) => index,
            None => {
                self.next_seq += 1;
                self.keys.insert(key, self.next_seq);
                self.entries.push_back(Entry {
                    seq: self.next_seq,
                    device_id: device_id.to_string(),
                    request_id: event.id.clone(),
                    method: String::new(),
                    url: String::new(),
                    state: State::Pending,
                    status: None,
                    failure: None,
                    duration: None,
                    // Sem a requisição, o início é deduzido da duração.
                    started_at: event.time - event.duration.unwrap_or(0.0),
                    ended_at: None,
                    started_arrival: None,
                    ended_arrival: None,
                    request_headers: Vec::new(),
                    request_body: None,
                    response_headers: Vec::new(),
                    response_body: None,
                });
                self.entries.len() - 1
            }
        };

        let body_limit = self.limits.body;
        let entry = &mut self.entries[index];
        let size_before = if existing.is_some() { entry.size() } else { 0 };

        let url = truncate(event.url, MAX_URL).0;
        // A URL da resposta pode diferir por redirecionamento; vale a pedida.
        if stage == Stage::Request || entry.url.is_empty() {
            entry.url = url;
            entry.method = event.method;
        }
        match stage {
            Stage::Request => {
                entry.started_at = event.time;
                entry.started_arrival = Some(arrival);
                entry.request_headers = event.headers;
                entry.request_body = event.body.map(|b| limit_body(b, body_limit));
            }
            Stage::Response => {
                entry.state = State::Completed;
                entry.status = event.status;
                entry.failure = None;
                entry.duration = event.duration;
                entry.ended_at = Some(event.time);
                entry.ended_arrival = Some(arrival);
                entry.response_headers = event.headers;
                entry.response_body = event.body.map(|b| limit_body(b, body_limit));
            }
            Stage::Error => {
                entry.state = State::Failed;
                entry.failure = Some(event.reason.unwrap_or(FailureReason::Network));
                entry.duration = event.duration;
                entry.ended_at = Some(event.time);
                entry.ended_arrival = Some(arrival);
            }
        }

        let seq = entry.seq;
        self.bytes = self.bytes - size_before + entry.size();
        let removed = self.evict();
        Changes {
            upserted: (!removed.contains(&seq)).then_some(seq),
            removed,
        }
    }

    /// Marca como interrompidas as pendentes de um dispositivo que desconectou.
    pub fn interrupt(&mut self, device_id: &str) -> Vec<u64> {
        self.entries
            .iter_mut()
            .filter(|e| e.device_id == device_id && e.state == State::Pending)
            .map(|e| {
                e.state = State::Interrupted;
                e.seq
            })
            .collect()
    }

    /// Apaga tudo, ou só as entradas de um dispositivo.
    pub fn clear(&mut self, device_id: Option<&str>) -> Vec<u64> {
        let (gone, kept): (VecDeque<Entry>, _) = std::mem::take(&mut self.entries)
            .into_iter()
            .partition(|e| device_id.is_none_or(|id| e.device_id == id));
        self.entries = kept;
        gone.iter().for_each(|entry| self.forget(entry));
        gone.iter().map(|entry| entry.seq).collect()
    }

    fn evict(&mut self) -> Vec<u64> {
        let mut removed = Vec::new();
        while self.entries.len() > self.limits.entries
            || (self.bytes > self.limits.bytes && self.entries.len() > 1)
        {
            let Some(old) = self.entries.pop_front() else {
                break;
            };
            self.forget(&old);
            removed.push(old.seq);
        }
        removed
    }
}

fn field_size(field: &FormField) -> usize {
    let len = |value: &Option<String>| value.as_ref().map_or(0, String::len);
    field.name.len() + len(&field.value) + len(&field.file_name) + len(&field.content_type)
}

fn body_size(body: &Body) -> usize {
    match body {
        Body::Text { text, .. } => text.len(),
        Body::Form { fields, .. } => fields.iter().map(field_size).sum(),
        Body::Binary { content_type, .. } => content_type.as_ref().map_or(0, String::len),
        Body::Unreadable { reason } => reason.len(),
    }
}

/// O SDK já limita os bodies; o desktop não depende disso.
fn limit_body(body: Body, limit: usize) -> Body {
    match body {
        Body::Text {
            text,
            size,
            truncated,
        } => {
            let size = size.max(text.len() as u64);
            let (text, cut) = truncate(text, limit);
            Body::Text {
                text,
                size,
                truncated: truncated || cut,
            }
        }
        Body::Form { fields, truncated } => {
            let mut left = limit;
            let mut cut = false;
            let fields = fields
                .into_iter()
                .map(|mut field| {
                    field.value = field.value.map(|value| {
                        let (value, shortened) = truncate(value, left);
                        left -= value.len();
                        cut |= shortened;
                        value
                    });
                    field
                })
                .collect();
            Body::Form {
                fields,
                truncated: truncated || cut,
            }
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;

    fn event(id: &str, extra: Value) -> NetworkEvent {
        let mut base = json!({
            "id": id, "method": "GET", "url": "https://api.test/x", "time": 1000
        });
        base.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        serde_json::from_value(base).unwrap()
    }

    fn text(content: &str) -> Value {
        json!({ "kind": "text", "text": content, "size": content.len(), "truncated": false })
    }

    fn request(store: &mut Store, device: &str, id: &str, extra: Value) -> Changes {
        store.apply(device, Stage::Request, event(id, extra), 1)
    }

    fn response(store: &mut Store, device: &str, id: &str, status: u16) -> Changes {
        let extra = json!({ "status": status, "duration": 40, "time": 1040 });
        store.apply(device, Stage::Response, event(id, extra), 2)
    }

    fn only(store: &Store) -> &Entry {
        assert_eq!(store.entries.len(), 1);
        &store.entries[0]
    }

    #[test]
    fn correlates_request_and_response() {
        let mut store = Store::default();
        let extra = json!({ "body": text("enviado"), "headers": [["X-A", "1"]] });
        request(&mut store, "a", "1", extra);
        assert_eq!(only(&store).state, State::Pending);
        response(&mut store, "a", "1", 201);
        let entry = only(&store);
        assert_eq!(
            (entry.state, entry.status, entry.duration),
            (State::Completed, Some(201), Some(40.0))
        );
        assert!(matches!(&entry.request_body, Some(Body::Text { text, .. }) if text == "enviado"));
        assert_eq!(entry.request_headers, vec![("X-A".into(), "1".into())]);
    }

    #[test]
    fn an_error_marks_the_entry_failed_with_its_reason() {
        let mut store = Store::default();
        request(&mut store, "a", "1", json!({}));
        let extra = json!({ "reason": "timeout", "duration": 5000, "time": 6000 });
        store.apply("a", Stage::Error, event("1", extra), 2);
        let entry = only(&store);
        assert_eq!(
            (entry.state, entry.failure, entry.status),
            (State::Failed, Some(FailureReason::Timeout), None)
        );
    }

    #[test]
    fn same_request_id_on_other_device_is_another_entry() {
        let mut store = Store::default();
        request(&mut store, "a", "1", json!({}));
        request(&mut store, "b", "1", json!({}));
        assert_eq!(store.entries.len(), 2);
    }

    #[test]
    fn keeps_the_received_method() {
        let mut store = Store::default();
        request(&mut store, "a", "1", json!({ "method": "PROPFIND" }));
        assert_eq!(only(&store).method, "PROPFIND");
    }

    #[test]
    fn orphan_response_creates_an_entry() {
        let mut store = Store::default();
        response(&mut store, "a", "9", 200);
        let entry = only(&store);
        assert_eq!(entry.state, State::Completed);
        assert_eq!(entry.started_at, 1000.0);
        assert_eq!(
            (entry.method.as_str(), entry.url.as_str()),
            ("GET", "https://api.test/x")
        );
    }

    #[test]
    fn a_redirected_response_keeps_the_requested_url() {
        let mut store = Store::default();
        request(&mut store, "a", "1", json!({}));
        let extra = json!({ "status": 200, "url": "https://api.test/destino" });
        store.apply("a", Stage::Response, event("1", extra), 2);
        assert_eq!(only(&store).url, "https://api.test/x");
    }

    #[test]
    fn interrupted_entries_still_accept_a_late_response() {
        let mut store = Store::default();
        request(&mut store, "a", "1", json!({}));
        request(&mut store, "b", "2", json!({}));
        assert_eq!(store.interrupt("a"), vec![1]);
        assert_eq!(store.get(1).unwrap().state, State::Interrupted);
        assert_eq!(store.get(2).unwrap().state, State::Pending);
        response(&mut store, "a", "1", 200);
        assert_eq!(store.get(1).unwrap().state, State::Completed);
    }

    #[test]
    fn evicts_the_oldest_by_count() {
        let mut store = Store::with_limits(Limits {
            entries: 2,
            ..Default::default()
        });
        request(&mut store, "a", "1", json!({}));
        request(&mut store, "a", "2", json!({}));
        let changes = request(&mut store, "a", "3", json!({}));
        assert_eq!(
            changes,
            Changes {
                upserted: Some(3),
                removed: vec![1]
            }
        );
        assert!(store.get(1).is_none());
        // A resposta da descartada volta como órfã, com novo `seq`.
        assert_eq!(response(&mut store, "a", "1", 200).upserted, Some(4));
    }

    #[test]
    fn evicts_by_total_bytes_and_keeps_the_count_right() {
        let mut store = Store::with_limits(Limits {
            bytes: 300,
            ..Default::default()
        });
        for id in ["1", "2", "3"] {
            request(
                &mut store,
                "a",
                id,
                json!({ "body": text(&"x".repeat(100)) }),
            );
        }
        assert_eq!(store.entries.len(), 2);
        assert_eq!(
            store.bytes,
            store.entries.iter().map(Entry::size).sum::<usize>()
        );
        store.clear(None);
        assert_eq!(store.bytes, 0);
    }

    #[test]
    fn truncates_text_bodies_on_a_utf8_boundary() {
        let mut store = Store::with_limits(Limits {
            body: 5,
            ..Default::default()
        });
        request(&mut store, "a", "1", json!({ "body": text("ááááá") }));
        assert_eq!(
            only(&store).request_body,
            Some(Body::Text {
                text: "áá".into(),
                size: 10,
                truncated: true
            })
        );
    }

    #[test]
    fn form_values_share_the_body_limit() {
        let mut store = Store::with_limits(Limits {
            body: 6,
            ..Default::default()
        });
        let form = json!({ "kind": "form", "fields": [
            { "name": "a", "value": "1234" },
            { "name": "b", "value": "5678" }
        ] });
        request(&mut store, "a", "1", json!({ "body": form }));
        let Some(Body::Form { fields, truncated }) = &only(&store).request_body else {
            panic!("form")
        };
        assert!(truncated);
        assert_eq!(fields[1].value.as_deref(), Some("56"));
    }

    #[test]
    fn clear_can_target_one_device() {
        let mut store = Store::default();
        request(&mut store, "a", "1", json!({}));
        request(&mut store, "b", "2", json!({}));
        assert_eq!(store.clear(Some("a")), vec![1]);
        assert_eq!(only(&store).device_id, "b");
        assert!(store.lost_since("a", 0) && !store.lost_since("a", 1));
        assert!(!store.lost_since("b", 0));
    }
}
