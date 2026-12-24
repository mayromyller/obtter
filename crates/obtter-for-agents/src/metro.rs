//! Stack trace de JavaScript, pelo canal de debug do Metro.
//!
//! A conexão dura só o tempo da consulta: o Metro aceita um debugger por app, e a mais nova
//! desconecta a anterior, como o React Native DevTools.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::time::{timeout, Instant};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

pub const DEFAULT_PORT: u16 = 8081;

const CONNECT: Duration = Duration::from_secs(2);
/// O Metro reenvia os erros anteriores em sequência; o silêncio indica o fim.
const QUIET: Duration = Duration::from_millis(500);
const LISTEN: Duration = Duration::from_secs(4);
/// A primeira consulta pode esperar o Metro montar o source map.
const SYMBOLICATE: Duration = Duration::from_secs(20);
const MAX_TARGETS: usize = 3;
const MAX_FRAMES: usize = 50;
const MAX_CAUSES: usize = 3;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Target {
    #[serde(default)]
    title: String,
    device_name: Option<String>,
    web_socket_debugger_url: Option<String>,
}

/// Uma posição, no bundle ou no código-fonte. Linha a partir de 1, coluna a partir de 0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Frame {
    file: Option<String>,
    line_number: Option<u32>,
    column: Option<u32>,
    #[serde(default)]
    method_name: String,
    #[serde(default, skip_serializing)]
    collapse: bool,
}

/// Um `console.error` visto pelo Metro.
#[derive(Debug)]
pub struct Seen {
    /// Como o log do aparelho o escreve.
    pub message: String,
    /// Primeira linha do objeto de erro, se houver um.
    pub error: Option<String>,
    time: f64,
    frames: Vec<Frame>,
    /// Para pedir ao Metro a causa do erro.
    object: Option<String>,
    causes: Vec<Cause>,
}

/// O erro que originou outro. Numa promise sem `catch`, só ele diz onde o app falhou.
#[derive(Debug)]
struct Cause {
    title: String,
    frames: Vec<Frame>,
}

/// Stack trace da ocorrência aceita por `matches` mais próxima de `time`.
pub async fn stack_trace(
    port: u16,
    device: &str,
    time: f64,
    matches: impl Fn(&Seen) -> bool,
) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .no_proxy()
        .connect_timeout(CONNECT)
        .build()
        .map_err(|error| error.to_string())?;
    let base = format!("http://localhost:{port}");
    let targets: Vec<Target> = async {
        let response = client
            .get(format!("{base}/json/list"))
            .timeout(CONNECT)
            .send()
            .await?;
        response.error_for_status()?.json().await
    }
    .await
    .map_err(|_| format!("o Metro não respondeu na porta {port}"))?;

    let paths = paths(&targets, device)?;
    let mut found = None;
    for path in paths.iter().take(MAX_TARGETS) {
        // Um app que não responde não impede a consulta aos outros.
        found = find(port, path, time, &matches).await;
        if found.is_some() {
            break;
        }
    }
    let found = found.ok_or("o Metro não tem mais este erro, o que pode ocorrer após um reload")?;

    let mut own = symbolicate(&client, &base, &found.frames).await?;
    let mut text = String::new();
    for cause in &found.causes {
        let stack = symbolicate(&client, &base, &cause.frames).await?;
        // Sem nenhuma linha do app, o erro de fora só repete o tratador do React Native.
        if own.iter().any(is_app) || !stack.iter().any(is_app) {
            text.push_str(&write(&own));
            text.push('\n');
        }
        text.push_str(&format!("causado por {}\n", cause.title));
        own = stack;
    }
    text.push_str(&write(&own));
    Ok(text)
}

async fn symbolicate(
    client: &reqwest::Client,
    base: &str,
    frames: &[Frame],
) -> Result<Vec<Frame>, String> {
    let body: Result<Value, reqwest::Error> = async {
        let response = client
            .post(format!("{base}/symbolicate"))
            .timeout(SYMBOLICATE)
            .json(&json!({ "stack": frames }))
            .send()
            .await?;
        response.error_for_status()?.json().await
    }
    .await;
    body.ok()
        .and_then(|body| serde_json::from_value(body.get("stack")?.clone()).ok())
        .ok_or("o Metro não conseguiu converter o stack trace para o código-fonte".into())
}

/// Caminhos dos canais de debug do aparelho. Só o caminho: a conexão é sempre local.
fn paths(targets: &[Target], device: &str) -> Result<Vec<String>, String> {
    let of_device = |target: &&Target| {
        target.device_name.as_deref() == Some(device) || target.title.contains(device)
    };
    let mut chosen: Vec<&Target> = targets.iter().filter(of_device).collect();
    if chosen.is_empty() && targets.len() == 1 {
        chosen = targets.iter().collect();
    }
    let paths: Vec<String> = chosen
        .iter()
        .filter_map(|target| {
            let (_, rest) = target.web_socket_debugger_url.as_ref()?.split_once("://")?;
            Some(rest[rest.find('/')?..].to_string())
        })
        .collect();
    if paths.is_empty() {
        return Err("o Metro não tem este app conectado".into());
    }
    Ok(paths)
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// O erro aceito mais próximo de `time`, com as causas dele.
async fn find(port: u16, path: &str, time: f64, matches: &impl Fn(&Seen) -> bool) -> Option<Seen> {
    let mut request = format!("ws://localhost:{port}{path}")
        .into_client_request()
        .ok()?;
    let origin = HeaderValue::from_str(&format!("http://localhost:{port}")).ok()?;
    request.headers_mut().insert("Origin", origin);
    let (mut socket, _) = timeout(CONNECT, tokio_tungstenite::connect_async(request))
        .await
        .ok()?
        .ok()?;
    let enable = json!({ "id": 1, "method": "Runtime.enable" }).to_string();
    socket.send(Message::text(enable)).await.ok()?;

    let mut seen = Vec::new();
    let end = Instant::now() + LISTEN;
    let mut enabled = false;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        let wait = if enabled { left.min(QUIET) } else { left };
        let Ok(Some(Ok(message))) = timeout(wait, socket.next()).await else {
            break;
        };
        let Message::Text(text) = message else {
            continue;
        };
        let Ok(message) = serde_json::from_str::<Value>(text.as_str()) else {
            continue;
        };
        enabled |= message["id"] == 1;
        if message["method"] == "Runtime.consoleAPICalled" && message["params"]["type"] == "error" {
            seen.push(read(&message["params"]));
        }
    }
    let mut found = seen
        .into_iter()
        .filter(|seen| !seen.frames.is_empty() && matches(seen))
        .min_by(|a, b| (a.time - time).abs().total_cmp(&(b.time - time).abs()));
    if let Some(found) = &mut found {
        let mut object = found.object.take();
        while let Some(id) = object.filter(|_| found.causes.len() < MAX_CAUSES) {
            let Some((cause, next)) = cause(&mut socket, &id).await else {
                break;
            };
            found.causes.push(cause);
            object = next;
        }
    }
    let _ = socket.close(None).await;
    found
}

/// A propriedade `cause` de um erro e o id dela.
async fn cause(socket: &mut Socket, object: &str) -> Option<(Cause, Option<String>)> {
    const ID: u32 = 2;
    let ask = json!({
        "id": ID,
        "method": "Runtime.getProperties",
        "params": { "objectId": object, "ownProperties": true },
    });
    socket.send(Message::text(ask.to_string())).await.ok()?;
    let reply = timeout(CONNECT, async {
        while let Some(Ok(message)) = socket.next().await {
            let reply = message.to_text().ok().map(serde_json::from_str::<Value>);
            match reply {
                Some(Ok(reply)) if reply["id"] == ID => return Some(reply),
                _ => {}
            }
        }
        None
    })
    .await
    .ok()??;
    let value = reply["result"]["result"]
        .as_array()?
        .iter()
        .find(|property| property["name"] == "cause")?
        .get("value")?;
    let description = value["description"].as_str()?;
    let frames = parse(description);
    (!frames.is_empty()).then(|| {
        let cause = Cause {
            title: title(description),
            frames,
        };
        (cause, value["objectId"].as_str().map(String::from))
    })
}

fn read(params: &Value) -> Seen {
    let mut message = Vec::new();
    let mut error = None;
    let mut frames = Vec::new();
    let mut object = None;
    for arg in params["args"].as_array().into_iter().flatten() {
        if let Some(text) = arg["value"].as_str() {
            message.push(text.to_string());
            if frames.is_empty() {
                frames = parse(text);
            }
        } else if let Some(description) = arg["description"].as_str() {
            let title = title(description);
            message.push(format!("[{title}]"));
            let stack = parse(description);
            if !stack.is_empty() {
                error.get_or_insert(title);
                frames = stack;
                object = arg["objectId"].as_str().map(String::from);
            }
        } else if !arg["value"].is_null() {
            message.push(arg["value"].to_string());
        }
    }
    if frames.is_empty() {
        frames = params["stackTrace"]["callFrames"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(call_frame)
            .take(MAX_FRAMES)
            .collect();
    }
    Seen {
        message: message.join(" "),
        error,
        time: params["timestamp"].as_f64().unwrap_or(0.0),
        frames,
        object,
        causes: Vec::new(),
    }
}

/// A mensagem do erro, sem o stack trace. Ela pode ter mais de uma linha.
fn title(description: &str) -> String {
    let lines: Vec<&str> = description
        .lines()
        .take_while(|line| !line.trim_start().starts_with("at "))
        .collect();
    lines.join("\n").trim_end().to_string()
}

/// Linhas `at nome (arquivo:linha:coluna)` de um erro do Hermes, com a coluna a partir de 1.
fn parse(description: &str) -> Vec<Frame> {
    description
        .lines()
        .filter_map(|line| {
            let line = line.trim().strip_prefix("at ")?;
            let (name, place) = match line.strip_suffix(')').and_then(|l| l.rsplit_once(" (")) {
                Some((name, place)) => (name, place),
                None => ("", line),
            };
            let (rest, column) = place.rsplit_once(':')?;
            let (file, row) = rest.rsplit_once(':')?;
            // Código interno do Hermes, sem arquivo no projeto.
            if file.starts_with("address at ") {
                return None;
            }
            Some(Frame {
                file: Some(file.to_string()),
                line_number: Some(row.parse().ok()?),
                column: Some(column.parse::<u32>().ok()?.saturating_sub(1)),
                method_name: name.to_string(),
                collapse: false,
            })
        })
        .take(MAX_FRAMES)
        .collect()
}

/// O protocolo do Chrome conta as linhas a partir de 0.
fn call_frame(frame: &Value) -> Option<Frame> {
    Some(Frame {
        file: Some(frame["url"].as_str()?.to_string()),
        line_number: Some(u32::try_from(frame["lineNumber"].as_u64()?).ok()? + 1),
        column: Some(u32::try_from(frame["columnNumber"].as_u64()?).ok()?),
        method_name: frame["functionName"].as_str().unwrap_or("").to_string(),
        collapse: false,
    })
}

/// Uma linha por posição. As das bibliotecas só ficam se não houver nenhuma do app.
fn write(stack: &[Frame]) -> String {
    let place = |frame: &Frame| {
        let (file, line) = (frame.file.as_ref()?, frame.line_number?);
        let name = match frame.method_name.as_str() {
            "" => "(anônima)",
            name => name,
        };
        let column = frame.column.map_or(0, |column| column + 1);
        Some(format!("{name} ({file}:{line}:{column})"))
    };
    let app: Vec<String> = stack
        .iter()
        .filter(|frame| is_app(frame))
        .filter_map(place)
        .collect();
    if app.is_empty() {
        return stack
            .iter()
            .filter_map(place)
            .collect::<Vec<_>>()
            .join("\n");
    }
    app.join("\n")
}

fn is_app(frame: &Frame) -> bool {
    let file = frame.file.as_deref().unwrap_or("/node_modules/");
    !frame.collapse && !file.contains("/node_modules/") && !file.starts_with("http")
}

#[cfg(test)]
pub mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    const BUNDLE: &str = "http://localhost:8081/index.bundle//&platform=android&dev=true";

    /// Um Metro de mentira com mensagens gravadas de um app real em React Native 0.84.
    pub async fn fake_metro() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut head = [0; 2048];
                    let size = stream.peek(&mut head).await.unwrap();
                    let head = String::from_utf8_lossy(&head[..size]).to_string();
                    if head.starts_with("GET /inspector") {
                        return debug(stream).await;
                    }
                    let mut request = vec![0; 16384];
                    let size = stream.read(&mut request).await.unwrap_or(0);
                    let request = String::from_utf8_lossy(&request[..size]).to_string();
                    let body = if head.starts_with("GET /json/list") {
                        json!([{
                            "title": "com.obtterexample (RMX3241)",
                            "description": "React Native Bridgeless [C++ connection]",
                            "webSocketDebuggerUrl":
                                "ws://metro.invalid:8081/inspector/debug?device=59a1&page=1",
                        }])
                    } else if request.contains("23389") {
                        json!({ "stack": [
                            { "file": "/app/node_modules/react-native/T.js", "lineNumber": 40, "column": 6, "methodName": "onUnhandled" },
                        ] })
                    } else {
                        json!({ "stack": [
                            { "file": "/app/node_modules/promise/on.js", "lineNumber": 9, "column": 1, "methodName": "onUnhandled" },
                            { "file": "/app/App.tsx", "lineNumber": 55, "column": 24, "methodName": "calcularParcela" },
                            { "file": "/app/App.tsx", "lineNumber": 64, "column": 19, "methodName": "" },
                            { "file": "/app/node_modules/react-native/P.js", "lineNumber": 1, "column": 1, "methodName": "press", "collapse": true },
                        ] })
                    }
                    .to_string();
                    let reply = format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(reply.as_bytes()).await;
                });
            }
        });
        port
    }

    async fn debug(stream: tokio::net::TcpStream) {
        let mut socket = tokio_tungstenite::accept_async(stream).await.unwrap();
        let _ = socket.next().await;
        let description = format!(
            "TypeError: Cannot read property 'installments' of undefined\n    at calcularParcela ({BUNDLE}:101835:25)\n    at anonymous ({BUNDLE}:101844:20)"
        );
        for message in [
            json!({ "id": 1, "result": {} }),
            json!({ "method": "Runtime.consoleAPICalled", "params": {
                "type": "log", "timestamp": 1.0, "args": [{ "type": "string", "value": "Running" }],
            } }),
            json!({ "method": "Runtime.consoleAPICalled", "params": {
                "type": "error", "timestamp": 1000.0,
                "args": [{ "type": "object", "subtype": "error", "className": "Error", "description": description }],
            } }),
        ] {
            let _ = socket.send(Message::text(message.to_string())).await;
        }
        // Uma promise sem `catch`: o erro de fora só tem o tratador do React Native.
        let promise = json!({ "method": "Runtime.consoleAPICalled", "params": {
            "type": "error", "timestamp": 2000.0,
            "args": [{ "type": "object", "objectId": "7", "description": format!(
                "Error: Uncaught (in promise, id: 0): \"TypeError: x\"\n    at onUnhandled ({BUNDLE}:23389:59)\n    at onUnhandled (address at InternalBytecode.js:1:5443)"
            ) }],
        } });
        let _ = socket.send(Message::text(promise.to_string())).await;
        while let Some(Ok(message)) = socket.next().await {
            let Ok(Ok(ask)) = message.to_text().map(serde_json::from_str::<Value>) else {
                break;
            };
            assert_eq!(ask["params"]["objectId"], "7");
            let reply = json!({ "id": ask["id"], "result": { "result": [
                { "name": "message", "value": { "type": "string", "value": "Uncaught" } },
                { "name": "cause", "value": { "type": "object", "description": format!(
                    "TypeError: x\n    at calcularParcela ({BUNDLE}:101835:25)"
                ) } },
            ] } });
            let _ = socket.send(Message::text(reply.to_string())).await;
        }
    }

    #[tokio::test]
    async fn brings_the_app_frames_of_the_matching_error() {
        let port = fake_metro().await;
        let stack = stack_trace(port, "RMX3241", 1000.0, |seen| {
            seen.message == "[TypeError: Cannot read property 'installments' of undefined]"
        })
        .await;
        assert_eq!(
            stack.unwrap(),
            "calcularParcela (/app/App.tsx:55:25)\n(anônima) (/app/App.tsx:64:20)"
        );
        let other = stack_trace(port, "RMX3241", 0.0, |_| false).await;
        assert!(other.unwrap_err().contains("não tem mais este erro"));
    }

    #[tokio::test]
    async fn an_unhandled_promise_shows_where_the_app_failed() {
        let port = fake_metro().await;
        let stack = stack_trace(port, "RMX3241", 2000.0, |seen| {
            seen.message.contains("in promise")
        })
        .await;
        assert_eq!(
            stack.unwrap(),
            "causado por TypeError: x\ncalcularParcela (/app/App.tsx:55:25)\n(anônima) (/app/App.tsx:64:20)"
        );
    }

    #[tokio::test]
    async fn explains_when_metro_is_absent() {
        let port = {
            let free = TcpListener::bind("127.0.0.1:0").await.unwrap();
            free.local_addr().unwrap().port()
        };
        let error = stack_trace(port, "x", 0.0, |_| true).await.unwrap_err();
        assert!(error.contains("não respondeu"), "{error}");
    }

    #[test]
    fn reads_console_arguments_and_positions() {
        let seen = read(&json!({ "args": [
            { "type": "string", "value": "Falhou:" },
            { "type": "object", "description": format!("Error: x\ny\n    at f ({BUNDLE}:10:5)\n    at {BUNDLE}:11:6") },
        ] }));
        assert_eq!(seen.message, "Falhou: [Error: x\ny]");
        assert_eq!(seen.error.as_deref(), Some("Error: x\ny"));
        assert_eq!(seen.frames.len(), 2);
        assert_eq!(seen.frames[0].file.as_deref(), Some(BUNDLE));
        assert_eq!(
            (seen.frames[0].line_number, seen.frames[0].column),
            (Some(10), Some(4))
        );
        // Sem um objeto de erro, vale a origem da chamada.
        let plain = read(&json!({
            "args": [{ "type": "string", "value": "só texto" }],
            "stackTrace": { "callFrames": [{ "url": BUNDLE, "lineNumber": 9, "columnNumber": 4, "functionName": "f" }] },
        }));
        assert_eq!(plain.frames, seen.frames[..1]);
    }
}
