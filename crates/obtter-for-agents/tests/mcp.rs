//! O binário de verdade: MCP pela entrada e saída padrão e o app pelo WebSocket.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use futures_util::SinkExt;
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::Message;

struct Agent {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    id: u64,
}

impl Agent {
    fn start(port: u16) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_obtter-for-agents"))
            .arg("mcp")
            .env("OBTTER_PORT", port.to_string())
            .env("OBTTER_METRO_PORT", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let input = child.stdin.take().unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let mut agent = Self {
            child,
            input,
            output,
            id: 0,
        };
        let info = agent.request(
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "teste", "version": "0" } }),
        );
        assert_eq!(info["serverInfo"]["name"], "obtter-for-agents");
        agent.write(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        agent
    }

    fn write(&mut self, message: Value) {
        writeln!(self.input, "{message}").unwrap();
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        self.id += 1;
        self.write(json!({ "jsonrpc": "2.0", "id": self.id, "method": method, "params": params }));
        loop {
            let mut line = String::new();
            assert!(
                self.output.read_line(&mut line).unwrap() > 0,
                "o servidor fechou"
            );
            // Qualquer outra coisa na saída padrão quebraria o protocolo.
            let reply: Value = serde_json::from_str(&line).unwrap();
            if reply["id"] == self.id {
                return reply["result"].clone();
            }
        }
    }

    fn call(&mut self, tool: &str, arguments: Value) -> String {
        let result = self.request(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        );
        result["content"][0]["text"].as_str().unwrap().to_string()
    }

    async fn wait(&mut self, tool: &str, arguments: Value, expected: &str) -> String {
        for _ in 0..100 {
            let text = self.call(tool, arguments.clone());
            if text.contains(expected) {
                return text;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        panic!("{tool} não mostrou {expected}");
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[tokio::test]
async fn proves_a_fix_over_stdio() {
    let port = {
        let free = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        free.local_addr().unwrap().port()
    };
    let mut agent = Agent::start(port);
    let tools = agent.request("tools/list", json!({}));
    let names: Vec<&str> = tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    for name in [
        "status",
        "capture_start",
        "capture_report",
        "capture_compare",
        "network_search",
        "network_detail",
        "logs_search",
    ] {
        assert!(names.contains(&name), "falta {name}");
    }
    assert_eq!(names.len(), 7);
    assert!(agent.call("status", json!({})).contains("adb reverse"));

    let (mut app, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}"))
        .await
        .unwrap();
    let mut messages = vec![
        json!({ "type": "hello", "protocol": 1, "device": { "id": "d1", "name": "Pixel", "platform": "android" } }),
        json!({ "type": "native.logs.status", "capturing": true }),
    ];
    for message in messages.drain(..) {
        app.send(Message::text(message.to_string())).await.unwrap();
    }
    agent
        .wait("status", json!({}), "Logs nativos: ativos")
        .await;

    for (id, fails) in [("c1", true), ("c2", false)] {
        assert!(agent.call("capture_start", json!({})).contains(id));
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as f64;
        let request = json!({ "id": id, "method": "GET", "url": "https://api.test/cart" });
        for (kind, extra) in [
            ("network.request", json!({ "time": now })),
            (
                "network.response",
                json!({ "time": now + 5.0, "status": 200 }),
            ),
        ] {
            let mut message = request.clone();
            message["type"] = kind.into();
            for (key, value) in extra.as_object().unwrap() {
                message[key] = value.clone();
            }
            app.send(Message::text(message.to_string())).await.unwrap();
        }
        let level = if fails { "error" } else { "info" };
        let text = if fails { "[TypeError: x]" } else { "pronto" };
        let log = json!({ "type": "native.logs", "entries": [
            { "time": now + 10.0, "level": level, "tag": "ReactNativeJS", "message": text },
        ] });
        app.send(Message::text(log.to_string())).await.unwrap();
        agent
            .wait(
                "logs_search",
                json!({ "capture": id, "text": text }),
                "Logs encontrados",
            )
            .await;
        agent.call("capture_report", json!({ "capture": id }));
    }
    let verdict = agent.call("capture_compare", json!({ "before": "c1", "after": "c2" }));
    assert!(verdict.starts_with("O erro sumiu"), "{verdict}");
    let same = agent.request(
        "tools/call",
        json!({ "name": "capture_compare", "arguments": { "before": "c1", "after": "c9" } }),
    );
    assert_eq!(same["isError"], true);

    // Uma segunda sessão continua no ar e diz quem está com a porta.
    let mut second = Agent::start(port);
    let status = second.call("status", json!({}));
    assert!(status.contains("indisponível"), "{status}");
    #[cfg(target_os = "linux")]
    assert!(
        status.contains(&format!("pid {}", agent.child.id())),
        "{status}"
    );
    drop(agent);
    second.wait("status", json!({}), "aberta para o app").await;
}
