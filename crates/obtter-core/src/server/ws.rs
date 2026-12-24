//! Aceita conexões e entrega as mensagens ao `Core`.

use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::StreamExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, WebSocketConfig};
use tokio_tungstenite::tungstenite::Message;

use crate::core::Core;

const MAX_MESSAGE: usize = 32 << 20;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

pub async fn serve(
    listener: TcpListener,
    core: Arc<Mutex<Core>>,
    mut shutdown: watch::Receiver<bool>,
) {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            _ = shutdown.changed() => break,
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => {
                    connections.spawn(handle(stream, core.clone(), shutdown.clone()));
                }
                // Evita laço quente, por exemplo ao esgotar descritores.
                Err(_) => tokio::time::sleep(Duration::from_millis(200)).await,
            },
            Some(_) = connections.join_next() => {}
        }
    }
    drop(listener);
    while connections.join_next().await.is_some() {}
}

async fn handle(stream: TcpStream, core: Arc<Mutex<Core>>, mut shutdown: watch::Receiver<bool>) {
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE));
    let handshake =
        tokio_tungstenite::accept_hdr_async_with_config(stream, check_origin, Some(config));

    let mut socket = tokio::select! {
        _ = shutdown.changed() => return,
        result = tokio::time::timeout(HANDSHAKE_TIMEOUT, handshake) => match result {
            Ok(Ok(socket)) => socket,
            _ => return,
        },
    };

    let conn = core.lock().unwrap().open_connection();
    loop {
        tokio::select! {
            _ = shutdown.changed() => break,
            message = socket.next() => match message {
                Some(Ok(Message::Text(text))) => {
                    let reject = core.lock().unwrap().handle_message(conn, text.as_str());
                    if let Some(reject) = reject {
                        let frame = CloseFrame { code: reject.code.into(), reason: reject.reason.into() };
                        let _ = socket.close(Some(frame)).await;
                        break;
                    }
                }
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
        }
    }
    core.lock().unwrap().close_connection(conn);
}

#[allow(clippy::result_large_err)] // assinatura exigida pelo tungstenite
fn check_origin(request: &Request, response: Response) -> Result<Response, ErrorResponse> {
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .map(|v| v.to_str().unwrap_or("?"))
    };
    let (origin, host) = (header("origin"), header("host"));
    let allowed = origin_allowed(origin, host);
    eprintln!("[ws] conexão origin={origin:?} host={host:?} aceita={allowed}");
    if allowed {
        return Ok(response);
    }
    let mut rejection = ErrorResponse::new(Some("origin não permitida".into()));
    *rejection.status_mut() = StatusCode::FORBIDDEN;
    Err(rejection)
}

/// Bloqueia páginas de navegador, que sempre enviam a própria origem.
///
/// Sem `Origin` (Node, iOS) é aceito. Com `Origin` (React Native no Android, que a
/// deriva da URL de conexão), ela precisa ser igual ao `Host`, e o host precisa ser
/// `localhost` ou um IP, para não aceitar um domínio apontado para esta máquina.
fn origin_allowed(origin: Option<&str>, host: Option<&str>) -> bool {
    let Some(origin) = origin else { return true };
    let Some(host) = host else { return false };
    let Some((_, authority)) = origin.split_once("://") else {
        return false;
    };
    if !authority.eq_ignore_ascii_case(host) {
        return false;
    }
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(""),
        None => host.split(':').next().unwrap_or(""),
    };
    name.eq_ignore_ascii_case("localhost") || name.parse::<IpAddr>().is_ok()
}

#[cfg(test)]
mod tests {
    use futures_util::SinkExt;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    use super::*;
    use crate::network::store::State;

    #[test]
    fn origin_rules() {
        assert!(origin_allowed(None, Some("localhost:8552")));
        assert!(origin_allowed(
            Some("http://localhost:8552"),
            Some("localhost:8552")
        ));
        assert!(origin_allowed(
            Some("http://10.0.2.2:8552"),
            Some("10.0.2.2:8552")
        ));
        assert!(origin_allowed(
            Some("http://[::1]:8552"),
            Some("[::1]:8552")
        ));
        assert!(!origin_allowed(
            Some("https://site.example"),
            Some("localhost:8552")
        ));
        assert!(!origin_allowed(
            Some("http://localhost:3000"),
            Some("localhost:8552")
        ));
        assert!(!origin_allowed(
            Some("http://rebind.example:8552"),
            Some("rebind.example:8552")
        ));
        assert!(!origin_allowed(Some("null"), Some("localhost:8552")));
    }

    async fn wait_for(core: &Arc<Mutex<Core>>, ready: impl Fn(&mut Core) -> bool) {
        for _ in 0..200 {
            if ready(&mut core.lock().unwrap()) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("condição não atingida");
    }

    #[tokio::test]
    async fn receives_events_survives_garbage_and_marks_disconnect() {
        let core = Arc::new(Mutex::new(Core::default()));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (stop, signal) = watch::channel(false);
        let server = tokio::spawn(serve(listener, core.clone(), signal));

        let (mut client, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
        for message in [
            // Antes do `hello`, é ignorada.
            r#"{"type":"network.request","id":"0","method":"GET","url":"u","time":1}"#,
            r#"{"type":"native.logs","entries":[{"message":"antes do hello"}]}"#,
            "isto não é json",
            include_str!("../../../../protocol/fixtures/performance-sample.json"),
            include_str!("../../../../protocol/fixtures/hello.json"),
            r#"{"type":"network.request","id":"1","method":"GET","url":"u","time":1}"#,
            include_str!("../../../../protocol/fixtures/performance-sample.json"),
            include_str!("../../../../protocol/fixtures/native-logs-status.json"),
            include_str!("../../../../protocol/fixtures/native-logs.json"),
        ] {
            client.send(Message::text(message)).await.unwrap();
        }
        wait_for(&core, |c| c.network.summaries().len() == 1).await;
        wait_for(&core, |c| c.performance.samples("k3f9a1").len() == 1).await;
        wait_for(&core, |c| c.logs.entries("k3f9a1").len() == 3).await;
        let batch = core.lock().unwrap().flush().unwrap();
        let logs = batch.logs.unwrap();
        assert_eq!(logs.upserted.len(), 3);
        assert!(logs.upserted[2].previous_run);
        let performance = batch.performance.unwrap();
        assert_eq!(performance.appended[0].device_id, "k3f9a1");
        assert_eq!(performance.appended[0].samples[0].cpu, Some(23.5));
        let devices = core.lock().unwrap().snapshot().devices.unwrap();
        assert_eq!(devices[0].app_name.as_deref(), Some("Minha Loja"));
        assert!(devices[0].connected);
        assert!(devices[0].native_logs.as_ref().unwrap().capturing);
        assert_eq!(devices[0].logs_dropped, 3);

        client.close(None).await.unwrap();
        wait_for(&core, |c| {
            c.network.summaries()[0].state == State::Interrupted
        })
        .await;
        assert!(!core.lock().unwrap().snapshot().devices.unwrap()[0].connected);

        stop.send(true).unwrap();
        server.await.unwrap();
    }

    #[tokio::test]
    async fn closes_an_unsupported_protocol_version() {
        let core = Arc::new(Mutex::new(Core::default()));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (stop, signal) = watch::channel(false);
        let server = tokio::spawn(serve(listener, core.clone(), signal));

        let (mut client, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
        client
            .send(Message::text(r#"{"type":"hello","protocol":99}"#))
            .await
            .unwrap();
        let Some(Ok(Message::Close(Some(frame)))) = client.next().await else {
            panic!("esperava o fechamento")
        };
        assert_eq!(u16::from(frame.code), 4001);
        let batch = core.lock().unwrap().snapshot();
        assert!(batch.server.unwrap().warning.unwrap().contains("99"));
        assert!(batch.devices.unwrap().is_empty());

        stop.send(true).unwrap();
        server.await.unwrap();
    }

    #[tokio::test]
    async fn rejects_a_browser_origin() {
        let core = Arc::new(Mutex::new(Core::default()));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (stop, signal) = watch::channel(false);
        let server = tokio::spawn(serve(listener, core, signal));

        let mut request = url.into_client_request().unwrap();
        request
            .headers_mut()
            .insert("origin", "https://site.example".parse().unwrap());
        assert!(tokio_tungstenite::connect_async(request).await.is_err());

        stop.send(true).unwrap();
        server.await.unwrap();
    }
}
