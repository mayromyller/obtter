//! Buscas do agente na rede e nos logs. Só leem: não alteram o que a interface recebe.
//!
//! Todos os horários são do relógio do aparelho, em ms.

use std::collections::HashMap;
use std::str::FromStr;

use serde::Serialize;

use crate::capture::facts;
use crate::logs::store::{self as logs, Level};
use crate::network::store::{self as network, State, Summary};
use crate::protocol::{Body, FormField};

const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 200;
/// Em caracteres.
const MAX_PAGE: usize = 4000;
/// Em caracteres.
const MAX_MESSAGE: usize = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusFilter {
    Code(u16),
    /// Primeiro dígito: `4xx` é `Class(4)`.
    Class(u16),
    /// Terminou sem resposta, inclusive as canceladas. Um 500 não entra aqui.
    Failed,
    Pending,
    Interrupted,
}

impl StatusFilter {
    fn matches(self, entry: &network::Entry) -> bool {
        match self {
            Self::Code(code) => entry.status == Some(code),
            Self::Class(class) => entry.status.is_some_and(|status| status / 100 == class),
            Self::Failed => entry.state == State::Failed,
            Self::Pending => entry.state == State::Pending,
            Self::Interrupted => entry.state == State::Interrupted,
        }
    }
}

impl FromStr for StatusFilter {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let value = text.trim().to_ascii_lowercase();
        match (value.as_str(), value.as_bytes()) {
            ("failed", _) => Ok(Self::Failed),
            ("pending", _) => Ok(Self::Pending),
            ("interrupted", _) => Ok(Self::Interrupted),
            (_, [class @ b'1'..=b'5', b'x', b'x']) => Ok(Self::Class(u16::from(class - b'0'))),
            (code, [b'1'..=b'9', b'0'..=b'9', b'0'..=b'9']) => code
                .parse()
                .map(Self::Code)
                .map_err(|_| invalid_status(text)),
            _ => Err(invalid_status(text)),
        }
    }
}

fn invalid_status(text: &str) -> String {
    format!(
        "Status inválido: \"{text}\". Use um código (404), uma faixa (4xx, 5xx), failed, pending ou interrupted."
    )
}

/// Campos ausentes não filtram.
#[derive(Debug, Clone, Default)]
pub struct NetworkFilter {
    pub device_id: Option<String>,
    /// Trecho da URL, sem diferenciar maiúsculas.
    pub url: Option<String>,
    pub method: Option<String>,
    pub status: Option<StatusFilter>,
    /// Vale o que começou ou terminou entre `from` e `to`, inclusive.
    pub from: Option<f64>,
    pub to: Option<f64>,
    /// Padrão 50, no máximo 200.
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found<T> {
    pub items: Vec<T>,
    /// Quantos existem ao todo, sem o limite.
    pub total: usize,
}

/// Da mais nova à mais antiga.
pub fn network_search(store: &network::Store, filter: &NetworkFilter) -> Found<Summary> {
    let url = filter.url.as_deref().map(fold);
    let inside = |time| within(time, filter.from, filter.to);
    let mut found: Vec<&network::Entry> = store
        .iter()
        .filter(|e| {
            filter
                .device_id
                .as_ref()
                .is_none_or(|id| e.device_id == *id)
        })
        .filter(|e| {
            let method = filter.method.as_ref();
            method.is_none_or(|method| e.method.eq_ignore_ascii_case(method))
        })
        .filter(|e| filter.status.is_none_or(|status| status.matches(e)))
        .filter(|e| inside(e.started_at) || e.ended_at.is_some_and(inside))
        .filter(|e| url.as_ref().is_none_or(|url| fold(&e.url).contains(url)))
        .collect();
    found.sort_by(|a, b| {
        b.started_at
            .total_cmp(&a.started_at)
            .then(b.seq.cmp(&a.seq))
    });
    Found {
        total: found.len(),
        items: found
            .into_iter()
            .take(limit(filter.limit))
            .map(network::Entry::summary)
            .collect(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    RequestBody,
    ResponseBody,
}

/// Uma página de um body. Posições e tamanhos em caracteres.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    /// `None`: não há body, o que é diferente de um body vazio.
    pub text: Option<String>,
    pub total_chars: usize,
    /// Onde começa a próxima página, se houver.
    pub next_offset: Option<usize>,
    /// O body já chegou cortado: o que falta não está no obtter.
    pub truncated: bool,
}

/// `limit` zero vale o padrão, que é também o máximo: 4000.
pub fn network_detail(entry: &network::Entry, part: Part, offset: usize, limit: usize) -> Detail {
    let body = match part {
        Part::RequestBody => &entry.request_body,
        Part::ResponseBody => &entry.response_body,
    };
    let limit = if limit == 0 {
        MAX_PAGE
    } else {
        limit.min(MAX_PAGE)
    };
    let description;
    let (pieces, truncated) = match body {
        None => {
            return Detail {
                text: None,
                total_chars: 0,
                next_offset: None,
                truncated: false,
            }
        }
        Some(Body::Text {
            text, truncated, ..
        }) => (vec![text.as_str()], *truncated),
        Some(Body::Form { fields, truncated }) => (form_pieces(fields), *truncated),
        Some(Body::Binary { content_type, size }) => {
            let kind = content_type.as_deref().unwrap_or("tipo desconhecido");
            let size = size.map_or(String::new(), |size| format!(", {size} bytes"));
            description = format!("[binário: {kind}{size}]");
            (vec![description.as_str()], false)
        }
        Some(Body::Unreadable { reason }) => {
            description = format!("[ilegível: {reason}]");
            (vec![description.as_str()], false)
        }
    };
    let (text, total_chars) = page(&pieces, offset, limit);
    let next = offset.saturating_add(limit);
    Detail {
        text: Some(text),
        total_chars,
        next_offset: (next < total_chars).then_some(next),
        truncated,
    }
}

/// Um `nome=valor` por linha, em pedaços emprestados: um valor pode ter 2 MB.
fn form_pieces(fields: &[FormField]) -> Vec<&str> {
    let mut pieces = Vec::new();
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            pieces.push("\n");
        }
        pieces.extend([field.name.as_str(), "="]);
        let (file, kind) = (field.file_name.as_deref(), field.content_type.as_deref());
        if let Some(value) = &field.value {
            pieces.push(value);
        } else if file.is_some() || kind.is_some() {
            pieces.extend(["[arquivo: ", file.unwrap_or("sem nome")]);
            pieces.extend(kind.into_iter().flat_map(|kind| [", ", kind]));
            pieces.push("]");
        }
    }
    pieces
}

/// O trecho pedido dos pedaços em sequência e o total de caracteres. Só copia o trecho.
fn page(pieces: &[&str], offset: usize, limit: usize) -> (String, usize) {
    let mut text = String::new();
    let (mut skip, mut left, mut total) = (offset, limit, 0);
    for piece in pieces {
        let count = piece.chars().count();
        total += count;
        if skip >= count {
            skip -= count;
            continue;
        }
        let rest = &piece[byte_at(piece, skip)..];
        text.push_str(&rest[..byte_at(rest, left)]);
        left -= left.min(count - skip);
        skip = 0;
    }
    (text, total)
}

/// Posição em bytes do caractere `index`, ou o fim do texto.
fn byte_at(text: &str, index: usize) -> usize {
    text.char_indices()
        .nth(index)
        .map_or(text.len(), |(at, _)| at)
}

/// Campos ausentes não filtram.
#[derive(Debug, Clone, Default)]
pub struct LogsFilter {
    pub device_id: String,
    /// Trecho da mensagem, sem diferenciar maiúsculas.
    pub text: Option<String>,
    pub tag: Option<String>,
    pub min_level: Option<Level>,
    /// Inclusive, assim como `to`.
    pub from: Option<f64>,
    pub to: Option<f64>,
    /// Em grupos. Padrão 50, no máximo 200.
    pub limit: Option<usize>,
}

/// Entradas de mesmo nível, tag e título, sem contar os números que mudam.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogGroup {
    pub level: Level,
    pub tag: String,
    /// A da primeira ocorrência, com até 1000 caracteres.
    pub message: String,
    /// `message` não está inteira.
    pub truncated: bool,
    pub count: usize,
    pub first_time: f64,
    pub last_time: f64,
    pub first_seq: u64,
    pub last_seq: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogsFound {
    pub groups: Vec<LogGroup>,
    /// Sem o limite.
    pub total_groups: usize,
    /// Entradas encontradas, somando todos os grupos.
    pub total_entries: usize,
}

struct Group<'a> {
    first: &'a logs::Entry,
    last: &'a logs::Entry,
    count: usize,
}

impl From<Group<'_>> for LogGroup {
    fn from(group: Group) -> Self {
        let Group { first, last, count } = group;
        let end = byte_at(&first.message, MAX_MESSAGE);
        Self {
            level: first.level,
            tag: first.tag.clone(),
            message: first.message[..end].to_string(),
            truncated: first.truncated || end < first.message.len(),
            count,
            first_time: first.time,
            last_time: last.time,
            first_seq: first.seq,
            last_seq: last.seq,
        }
    }
}

/// Do grupo com a ocorrência mais nova ao mais antigo.
pub fn logs_search(store: &logs::Store, filter: &LogsFilter) -> LogsFound {
    let text = filter.text.as_deref().map(fold);
    let tag = filter.tag.as_deref().map(fold);
    let matches = store
        .iter(&filter.device_id)
        .filter(|e| filter.min_level.is_none_or(|level| e.level >= level))
        .filter(|e| within(e.time, filter.from, filter.to))
        .filter(|e| tag.as_ref().is_none_or(|tag| fold(&e.tag) == *tag))
        .filter(|e| {
            let text = text.as_ref();
            text.is_none_or(|text| fold(&e.message).contains(text))
        });

    let mut groups: Vec<Group> = Vec::new();
    let mut known: HashMap<(u8, &str, String), usize> = HashMap::new();
    let mut total_entries = 0;
    for entry in matches {
        total_entries += 1;
        // Não a primeira linha: ela é igual em toda queda do Android.
        let (title, _) = facts::headline(&entry.message);
        let key = (
            entry.level as u8,
            entry.tag.as_str(),
            facts::normalize(&title),
        );
        let index = *known.entry(key).or_insert(groups.len());
        let Some(group) = groups.get_mut(index) else {
            groups.push(Group {
                first: entry,
                last: entry,
                count: 1,
            });
            continue;
        };
        group.count += 1;
        // A ordem de chegada pode diferir da ordem dos horários.
        if entry.time < group.first.time {
            group.first = entry;
        }
        if entry.time >= group.last.time {
            group.last = entry;
        }
    }
    groups.sort_by(|a, b| {
        b.last
            .time
            .total_cmp(&a.last.time)
            .then(b.last.seq.cmp(&a.last.seq))
    });
    LogsFound {
        total_groups: groups.len(),
        total_entries,
        groups: groups
            .into_iter()
            .take(limit(filter.limit))
            .map(LogGroup::from)
            .collect(),
    }
}

fn limit(asked: Option<usize>) -> usize {
    asked.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT)
}

fn within(time: f64, from: Option<f64>, to: Option<f64>) -> bool {
    from.is_none_or(|from| time >= from) && to.is_none_or(|to| time <= to)
}

/// Minúsculas letra a letra: `str::to_lowercase` muda o sigma conforme a posição na palavra.
fn fold(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;
    use crate::network::store::Stage;
    use crate::protocol::LogLine;

    fn send(store: &mut network::Store, stage: Stage, id: &str, event: Value) {
        let mut base = json!({ "id": id, "method": "GET", "url": "https://api.test/x" });
        base.as_object_mut()
            .unwrap()
            .extend(event.as_object().unwrap().clone());
        store.apply("a", stage, serde_json::from_value(base).unwrap(), 1);
    }

    fn seqs(found: &Found<Summary>) -> Vec<u64> {
        found.items.iter().map(|item| item.seq).collect()
    }

    fn line(time: f64, level: &str, tag: &str, message: &str) -> LogLine {
        LogLine {
            time: Some(time),
            level: level.into(),
            tag: tag.into(),
            message: message.into(),
            ..Default::default()
        }
    }

    fn logs_of(device_id: &str) -> LogsFilter {
        LogsFilter {
            device_id: device_id.into(),
            ..Default::default()
        }
    }

    fn detail_of(body: Value, offset: usize, limit: usize) -> Detail {
        let mut store = network::Store::default();
        send(&mut store, Stage::Request, "1", json!({ "body": body }));
        network_detail(store.get(1).unwrap(), Part::RequestBody, offset, limit)
    }

    #[test]
    fn parses_status_filters() {
        assert_eq!("404".parse(), Ok(StatusFilter::Code(404)));
        assert_eq!(" 5XX ".parse(), Ok(StatusFilter::Class(5)));
        assert_eq!("Failed".parse(), Ok(StatusFilter::Failed));
        assert_eq!("pending".parse(), Ok(StatusFilter::Pending));
        assert_eq!("interrupted".parse(), Ok(StatusFilter::Interrupted));
        for invalid in ["", "+40", "40", "4040", "9xx", "4x", "éx", "ok"] {
            let error = invalid.parse::<StatusFilter>().unwrap_err();
            assert!(error.contains(&format!("\"{invalid}\"")), "{error}");
        }
    }

    #[test]
    fn network_filters_combine() {
        let mut store = network::Store::default();
        let order = json!({ "method": "POST", "url": "https://api.test/AÇÃO/1", "time": 100 });
        send(&mut store, Stage::Request, "1", order);
        send(
            &mut store,
            Stage::Response,
            "1",
            json!({ "status": 422, "time": 300 }),
        );
        send(&mut store, Stage::Request, "2", json!({ "time": 200 }));
        send(
            &mut store,
            Stage::Error,
            "2",
            json!({ "reason": "timeout", "time": 250 }),
        );
        // Chegou por último, mas começou antes das outras.
        send(&mut store, Stage::Request, "3", json!({ "time": 50 }));

        let search = |filter: NetworkFilter| seqs(&network_search(&store, &filter));
        let status = |text: &str| {
            search(NetworkFilter {
                status: Some(text.parse().unwrap()),
                ..Default::default()
            })
        };
        assert_eq!(search(NetworkFilter::default()), [2, 1, 3]);
        assert_eq!(status("422"), [1]);
        assert_eq!(status("4xx"), [1]);
        assert_eq!(status("5xx"), [0; 0]);
        assert_eq!(status("failed"), [2]);
        assert_eq!(status("pending"), [3]);

        // Só o fim da primeira está no intervalo.
        let mut filter = NetworkFilter {
            device_id: Some("a".into()),
            url: Some("ação".into()),
            method: Some("post".into()),
            status: Some(StatusFilter::Class(4)),
            from: Some(300.0),
            to: Some(400.0),
            limit: None,
        };
        assert_eq!(search(filter.clone()), [1]);
        filter.device_id = Some("b".into());
        assert_eq!(search(filter), [0; 0]);
    }

    #[test]
    fn network_limit_keeps_the_newest_and_the_total() {
        let mut store = network::Store::default();
        for i in 1..=210 {
            send(
                &mut store,
                Stage::Request,
                &i.to_string(),
                json!({ "time": 7 }),
            );
        }
        let search = |limit| {
            let filter = NetworkFilter {
                limit,
                ..Default::default()
            };
            network_search(&store, &filter)
        };
        assert_eq!((search(None).items.len(), search(None).total), (50, 210));
        assert_eq!(search(Some(999)).items.len(), 200);
        assert_eq!(seqs(&search(Some(2))), [210, 209]);
        let json = serde_json::to_value(search(Some(1))).unwrap();
        assert_eq!(json["items"][0]["startedAt"], 7.0);
    }

    #[test]
    fn detail_pages_join_back_into_the_body() {
        let content = "ação 🚀 é".repeat(1000);
        let body = json!({ "kind": "text", "text": content, "truncated": true });
        let (mut joined, mut offset, mut pages) = (String::new(), 0, 0);
        loop {
            let detail = detail_of(body.clone(), offset, 9999);
            assert_eq!(detail.total_chars, 8000);
            assert!(detail.truncated);
            joined += &detail.text.unwrap();
            pages += 1;
            match detail.next_offset {
                Some(next) => offset = next,
                None => break,
            }
        }
        assert_eq!((joined, pages), (content, 2));

        let slice = detail_of(body.clone(), 3, 3);
        assert_eq!(slice.text.as_deref(), Some("o 🚀"));
        assert_eq!(slice.next_offset, Some(6));
        assert_eq!(detail_of(body.clone(), 0, 0).next_offset, Some(4000));
        let past = detail_of(body, usize::MAX, 10);
        assert_eq!((past.text.as_deref(), past.next_offset), (Some(""), None));
    }

    #[test]
    fn detail_describes_every_kind_of_body() {
        let form = json!({ "kind": "form", "fields": [
            { "name": "título", "value": "olá" },
            { "name": "foto", "fileName": "eu.png", "contentType": "image/png" },
            { "name": "vazio" }
        ] });
        let whole = "título=olá\nfoto=[arquivo: eu.png, image/png]\nvazio=";
        let all = detail_of(form.clone(), 0, 0);
        assert_eq!(all.text.as_deref(), Some(whole));
        assert_eq!(all.total_chars, whole.chars().count());
        // O trecho atravessa os campos.
        let slice = detail_of(form, 5, 8);
        assert_eq!(slice.text.as_deref(), Some("o=olá\nfo"));
        assert_eq!(slice.next_offset, Some(13));

        let text = |body| detail_of(body, 0, 0).text;
        assert_eq!(
            text(json!({ "kind": "binary", "contentType": "image/png", "size": 5120 })).unwrap(),
            "[binário: image/png, 5120 bytes]"
        );
        assert_eq!(
            text(json!({ "kind": "unreadable", "reason": "stream" })).unwrap(),
            "[ilegível: stream]"
        );
        assert_eq!(text(json!({ "kind": "text", "text": "" })).unwrap(), "");
        assert_eq!(text(Value::Null), None);
    }

    #[test]
    fn groups_repeated_logs() {
        let mut store = logs::Store::default();
        let long = format!("falhou em 9 ms\n{}", "é".repeat(2000));
        store.push(
            "a",
            vec![
                line(20.0, "error", "App", "falhou em 12 ms\n\tat x"),
                line(40.0, "error", "App", "falhou em 7 ms"),
                // Atrasada: é a primeira pelo horário.
                line(10.0, "error", "App", &long),
                line(30.0, "warn", "App", "falhou em 12 ms"),
                line(50.0, "error", "Outra", "falhou em 12 ms"),
            ],
            0.0,
            1,
        );
        let found = logs_search(&store, &logs_of("a"));
        assert_eq!((found.total_groups, found.total_entries), (3, 5));
        let last_times: Vec<f64> = found.groups.iter().map(|g| g.last_time).collect();
        assert_eq!(last_times, [50.0, 40.0, 30.0]);
        let group = &found.groups[1];
        assert_eq!((group.count, group.first_time), (3, 10.0));
        assert_eq!((group.first_seq, group.last_seq), (3, 2));
        assert_eq!(group.message.chars().count(), 1000);
        assert!(group.truncated && group.message.starts_with("falhou em 9 ms"));

        let limited = LogsFilter {
            limit: Some(1),
            ..logs_of("a")
        };
        let found = logs_search(&store, &limited);
        assert_eq!(
            (found.groups.len(), found.total_groups, found.total_entries),
            (1, 3, 5)
        );
    }

    #[test]
    fn log_filters_combine_without_touching_what_the_interface_receives() {
        let mut store = logs::Store::with_limits(logs::Limits {
            entries: 4,
            ..Default::default()
        });
        store.push("a", vec![line(1.0, "info", "App", "antiga")], 0.0, 1);
        store.take_changes();
        store.push(
            "a",
            vec![
                line(10.0, "error", "App", "SESSÃO expirada"),
                line(20.0, "info", "App", "sessão aberta"),
                line(30.0, "error", "Outra", "sessão perdida"),
                line(90.0, "error", "App", "sessão fora do intervalo"),
            ],
            0.0,
            2,
        );
        let filter = LogsFilter {
            text: Some("Sessão".into()),
            tag: Some("app".into()),
            min_level: Some(Level::Warn),
            from: Some(10.0),
            to: Some(30.0),
            ..logs_of("a")
        };
        let found = logs_search(&store, &filter);
        assert_eq!(found.total_entries, 1);
        assert_eq!(found.groups[0].message, "SESSÃO expirada");
        assert_eq!(logs_search(&store, &logs_of("b")).total_entries, 0);

        assert!(store.has_changes());
        let (appended, removed) = store.take_changes();
        let appended: Vec<u64> = appended.iter().map(|e| e.seq).collect();
        assert_eq!((appended, removed), (vec![2, 3, 4, 5], vec![1]));
        logs_search(&store, &filter);
        assert!(!store.has_changes());
    }

    #[test]
    fn different_crashes_are_different_groups() {
        let mut store = logs::Store::default();
        let crash = |error: &str| {
            let message = format!("FATAL EXCEPTION: main\nProcess: com.x, PID: 1\n{error}");
            line(1.0, "error", "AndroidRuntime", &message)
        };
        let lines = vec![crash("java.lang.A: x"), crash("java.lang.B: y")];
        store.push("a", lines, 0.0, 1);
        assert_eq!(logs_search(&store, &logs_of("a")).total_groups, 2);
    }
}
