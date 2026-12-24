//! Servidor MCP que dá a um agente as evidências de um app React Native em execução.

mod metro;
mod port;
mod redact;
mod tools;

use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};

use obtter_core::core::Core;
use obtter_core::server::{Server, DEFAULT_PORT};
use rmcp::transport::stdio;
use rmcp::ServiceExt;

use redact::Redactor;
use tools::Tools;

const USAGE: &str = "Uso: obtter-for-agents mcp\n\n\
Servidor MCP por entrada e saída padrão, para ser iniciado por um agente.\n\n\
  OBTTER_PORT        porta em que o app se conecta (padrão 8552)\n\
  OBTTER_METRO_PORT  porta do Metro (padrão 8081)";

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args != ["mcp"] {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    match serve().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("obtter-for-agents: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn serve() -> Result<(), Box<dyn std::error::Error>> {
    let redactor = Arc::new(Mutex::new(Redactor::default()));
    let filter = redactor.clone();
    let core = Core::with_filter(Box::new(move |event| {
        filter
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .event(event);
    }));
    let core = Arc::new(Mutex::new(core));
    let mut server = Server::new(core.clone(), port_from("OBTTER_PORT", DEFAULT_PORT));
    server.start(false).await;

    let metro = port_from("OBTTER_METRO_PORT", metro::DEFAULT_PORT);
    let tools = Tools::new(core, redactor, server, metro);
    tools.serve(stdio()).await?.waiting().await?;
    Ok(())
}

fn port_from(name: &str, default: u16) -> u16 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}
