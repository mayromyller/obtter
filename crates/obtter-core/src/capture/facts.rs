//! Reconhece erros nos eventos crus e cria chaves que se repetem entre capturas.

use std::collections::HashMap;

use super::model::{ErrorFact, ErrorKind, Evidence, RequestFact, Source};
use crate::logs::store::{self as logs, Level};
use crate::network::store::{self as network, State};
use crate::protocol::{Body, FailureReason};
use crate::text::truncate;

/// Tag do `console.*` do React Native no logcat.
pub const JS_TAG: &str = "ReactNativeJS";
/// Aviso que o React Native registra ao abrir o app, com stack trace, sem ser uma falha.
const HARMLESS: &str = "ReactNoCrashSoftException";
const MAX_EXCERPT: usize = 2 * 1024;
const MAX_TITLE: usize = 300;
const MAX_DETAIL: usize = 8 * 1024;

impl ErrorKind {
    /// Um erro do app vem antes de uma resposta com falha, que vem antes do resto.
    pub fn rank(self) -> u8 {
        match self {
            Self::Crash | Self::Js | Self::Exception => 0,
            Self::Http => 1,
            Self::Log => 2,
        }
    }
}

/// Agrupa os erros por assinatura e os ordena: o primeiro é o principal.
/// `leading` e `stack` ficam vazios.
pub fn errors(evidence: &Evidence) -> Vec<ErrorFact> {
    let requests = evidence.requests.iter().filter_map(|e| request_error(e));
    let logs = evidence.logs.iter().filter_map(|e| log_error(e));
    let mut facts: Vec<ErrorFact> = Vec::new();
    let mut known: HashMap<String, usize> = HashMap::new();
    for fact in requests.chain(logs) {
        match known.get(&fact.signature) {
            Some(&index) => merge(&mut facts[index], fact),
            None => {
                known.insert(fact.signature.clone(), facts.len());
                facts.push(fact);
            }
        }
    }
    facts.sort_by(|a, b| {
        a.kind
            .rank()
            .cmp(&b.kind.rank())
            .then(b.last_time.total_cmp(&a.last_time))
    });
    facts
}

fn merge(into: &mut ErrorFact, other: ErrorFact) {
    into.count += other.count;
    into.last_time = into.last_time.max(other.last_time);
    if other.time < into.time {
        into.time = other.time;
        into.source = other.source;
        into.title = other.title;
        into.detail = other.detail;
        into.previous_run = other.previous_run;
    }
}

fn request_error(entry: &network::Entry) -> Option<ErrorFact> {
    if !is_failure(entry) {
        return None;
    }
    let time = entry.ended_at.unwrap_or(entry.started_at);
    Some(ErrorFact {
        kind: ErrorKind::Http,
        // Sem o status: a mesma chamada falhando de outro jeito ainda é o mesmo problema.
        signature: format!("http {}", request_key(&entry.method, &entry.url)),
        title: format!(
            "{} {} → {}",
            entry.method,
            path(&entry.url),
            outcome(entry.status, entry.failure)
        ),
        detail: None,
        stack: None,
        time,
        last_time: time,
        count: 1,
        source: Source::Network(entry.seq),
        previous_run: false,
        leading: Vec::new(),
    })
}

/// Cancelar uma requisição é normal; não conta como falha.
pub fn is_failure(entry: &network::Entry) -> bool {
    match entry.state {
        State::Completed => entry.status.is_some_and(|status| status >= 400),
        State::Failed => entry.failure != Some(FailureReason::Abort),
        State::Pending | State::Interrupted => false,
    }
}

/// `422`, `sem conexão`, `timeout`…
pub fn outcome(status: Option<u16>, failure: Option<FailureReason>) -> String {
    match (failure, status) {
        (Some(FailureReason::Network), _) => "falha de rede".into(),
        (Some(FailureReason::Timeout), _) => "timeout".into(),
        (Some(FailureReason::Abort), _) => "cancelada".into(),
        (None, Some(status)) => status.to_string(),
        (None, None) => "sem resposta".into(),
    }
}

/// O erro de uma única entrada, com o título e a assinatura usados no agrupamento.
pub fn log_error(entry: &logs::Entry) -> Option<ErrorFact> {
    let kind = log_kind(entry)?;
    let (title, detail) = headline(&entry.message);
    Some(ErrorFact {
        kind,
        signature: format!("{kind:?} {}", normalize(&title)).to_lowercase(),
        title,
        detail,
        stack: None,
        time: entry.time,
        last_time: entry.time,
        count: 1,
        source: Source::Log(entry.seq),
        previous_run: entry.previous_run,
        leading: Vec::new(),
    })
}

/// `None` se a entrada não é um erro.
pub fn log_kind(entry: &logs::Entry) -> Option<ErrorKind> {
    let has_stack = entry.message.contains("\n\tat ") || entry.message.contains("\n    at ");
    let native_crash =
        matches!(entry.tag.as_str(), "libc" | "DEBUG") && entry.level == Level::Fatal;
    let runtime_crash = entry.tag == "AndroidRuntime" && entry.message.starts_with("FATAL");
    if entry.level < Level::Warn {
        None
    } else if entry.message.contains(HARMLESS) {
        Some(ErrorKind::Log)
    } else if native_crash || runtime_crash || entry.previous_run {
        Some(ErrorKind::Crash)
    } else if entry.tag == JS_TAG {
        (entry.level >= Level::Error).then_some(ErrorKind::Js)
    } else if has_stack || entry.level == Level::Fatal {
        Some(ErrorKind::Exception)
    } else {
        (entry.level >= Level::Error).then_some(ErrorKind::Log)
    }
}

/// Separa a frase que identifica a mensagem do resto dela.
pub fn headline(message: &str) -> (String, Option<String>) {
    // O Android abre a mensagem de queda com a thread e o processo.
    let preamble = |line: &str| {
        line.trim().is_empty() || line.starts_with("FATAL") || line.starts_with("Process: ")
    };
    let mut rest = message;
    while let Some((line, after)) = rest.split_once('\n') {
        if !preamble(line) {
            break;
        }
        rest = after;
    }
    let (first, detail) = rest.split_once('\n').unwrap_or((rest, ""));
    // O console do React Native escreve erros entre colchetes.
    let first = first.trim().trim_start_matches("{ ");
    let first = first
        .strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
        .unwrap_or(first);
    let title = truncate(first.to_string(), MAX_TITLE).0;
    let detail = truncate(detail.trim_end().to_string(), MAX_DETAIL).0;
    (title, (!detail.is_empty()).then_some(detail))
}

/// `POST /orders/:id`: sem host, query nem identificadores.
pub fn request_key(method: &str, url: &str) -> String {
    let path: Vec<&str> = path(url)
        .split('/')
        .map(|part| if is_id(part) { ":id" } else { part })
        .collect();
    format!("{method} {}", path.join("/"))
}

/// Caminho da URL, sem host, query nem fragmento.
pub fn path(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| {
        rest.find('/').map_or("/", |start| &rest[start..])
    });
    rest.split(['?', '#']).next().unwrap_or(rest)
}

fn is_id(part: &str) -> bool {
    let has_digit = part.bytes().any(|b| b.is_ascii_digit());
    let only_digits = has_digit && part.bytes().all(|b| b.is_ascii_digit());
    let hex = part.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
    only_digits || (has_digit && (part.len() >= 20 || (hex && part.len() >= 8)))
}

/// Troca números e identificadores por `#`, para a mesma mensagem se repetir entre capturas.
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut token = String::new();
    let flush = |token: &mut String, out: &mut String| {
        if is_id(token) {
            out.push('#');
        } else {
            let mut in_number = false;
            for c in token.chars() {
                if !c.is_ascii_digit() {
                    out.push(c);
                } else if !in_number {
                    out.push('#');
                }
                in_number = c.is_ascii_digit();
            }
        }
        token.clear();
    };
    for c in text.chars() {
        if c.is_alphanumeric() || c == '-' {
            token.push(c);
        } else {
            flush(&mut token, &mut out);
            out.push(c);
        }
    }
    flush(&mut token, &mut out);
    out
}

impl From<&network::Entry> for RequestFact {
    fn from(entry: &network::Entry) -> Self {
        Self {
            seq: entry.seq,
            method: entry.method.clone(),
            url: entry.url.clone(),
            state: entry.state,
            status: entry.status,
            failure: entry.failure,
            started_at: entry.started_at,
            duration: entry.duration,
            request_body: entry.request_body.as_ref().map(excerpt),
            response_body: entry.response_body.as_ref().map(excerpt),
        }
    }
}

fn excerpt(body: &Body) -> String {
    let (text, cut) = match body {
        // Copia só o necessário: o body pode ter 2 MB.
        Body::Text {
            text, truncated, ..
        } => {
            let mut end = text.len().min(MAX_EXCERPT);
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            (text[..end].to_string(), *truncated || end < text.len())
        }
        Body::Form { fields, truncated } => {
            let fields: Vec<String> = fields
                .iter()
                .map(|f| {
                    let value = f.value.as_deref().or(f.file_name.as_deref());
                    format!("{}={}", f.name, value.unwrap_or_default())
                })
                .collect();
            let (text, cut) = truncate(fields.join("&"), MAX_EXCERPT);
            (text, cut || *truncated)
        }
        Body::Binary { content_type, size } => {
            let kind = content_type.as_deref().unwrap_or("tipo desconhecido");
            let size = size.map_or(String::new(), |size| format!(", {size} bytes"));
            (format!("[binário: {kind}{size}]"), false)
        }
        Body::Unreadable { reason } => (format!("[ilegível: {reason}]"), false),
    };
    if cut {
        format!("{text}…")
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(level: Level, tag: &str, message: &str) -> logs::Entry {
        logs::Entry {
            seq: 1,
            device_id: "a".into(),
            time: 1.0,
            level,
            tag: tag.into(),
            message: message.into(),
            pid: None,
            tid: None,
            truncated: false,
            previous_run: false,
            arrival: 1,
        }
    }

    // Mensagens copiadas de um aparelho com React Native 0.84.
    #[test]
    fn recognizes_the_errors_seen_on_a_real_device() {
        let js = log(
            Level::Error,
            JS_TAG,
            "[TypeError: Cannot read property 'installments' of undefined]",
        );
        assert_eq!(log_kind(&js), Some(ErrorKind::Js));
        assert_eq!(
            log_error(&js).unwrap().title,
            "TypeError: Cannot read property 'installments' of undefined"
        );

        let crash = log(
            Level::Error,
            "AndroidRuntime",
            "FATAL EXCEPTION: main\nProcess: com.x, PID: 22664\njava.lang.IllegalStateException: teste\n\tat com.x.A.b(A.kt:37)",
        );
        let fact = log_error(&crash).unwrap();
        assert_eq!(fact.kind, ErrorKind::Crash);
        assert_eq!(fact.title, "java.lang.IllegalStateException: teste");
        assert_eq!(fact.detail.as_deref(), Some("\tat com.x.A.b(A.kt:37)"));

        let storage = log(
            Level::Warn,
            "unknown:ReactNative",
            "Row too big to fit into CursorWindow requiredPos=0, totalRows=1\nandroid.database.sqlite.SQLiteBlobTooBigException: Row\n\tat android.database.X.y(X.java:1)",
        );
        assert_eq!(log_kind(&storage), Some(ErrorKind::Exception));

        let noise = log(
            Level::Error,
            "IPCThreadState",
            "attemptIncStrongHandle(65): Not supported",
        );
        assert_eq!(log_kind(&noise), Some(ErrorKind::Log));
        // Aparece em toda abertura do app no React Native 0.84.
        let soft = log(
            Level::Error,
            "unknown:ReactHost",
            "Unhandled SoftException\ncom.facebook.react.bridge.ReactNoCrashSoftException: x\n\tat com.x.A.b(A.kt:1)",
        );
        assert_eq!(log_kind(&soft), Some(ErrorKind::Log));
        assert_eq!(log_kind(&log(Level::Warn, JS_TAG, "aviso")), None);
        assert_eq!(log_kind(&log(Level::Info, JS_TAG, "T7 gravado")), None);
    }

    #[test]
    fn keys_ignore_what_changes_between_runs() {
        assert_eq!(
            request_key("GET", "https://api.test/v1/users/42?x=1#y"),
            "GET /v1/users/:id"
        );
        assert_eq!(
            request_key(
                "GET",
                "https://api.test/f/7d0ab586-9cf5-4bee-a1fa-e23aea0e8bbd"
            ),
            "GET /f/:id"
        );
        assert_eq!(request_key("GET", "https://api.test"), "GET /");
        assert_eq!(
            request_key("GET", "/relativo/feedback"),
            "GET /relativo/feedback"
        );
        assert_eq!(normalize("pid 123 falhou em 4.5s"), "pid # falhou em #.#s");
        assert_eq!(normalize("item 9f8e7d6c sumiu ação"), "item # sumiu ação");
    }
}
