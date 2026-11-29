//! Liga, desliga e reconfigura o servidor WebSocket.

pub mod ws;

use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex};

use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::core::{Core, ServerStatus};

pub const DEFAULT_PORT: u16 = 8552;

pub struct Server {
    core: Arc<Mutex<Core>>,
    port: u16,
    running: Option<(watch::Sender<bool>, JoinHandle<()>)>,
}

impl Server {
    pub fn new(core: Arc<Mutex<Core>>, port: u16) -> Self {
        Self {
            core,
            port,
            running: None,
        }
    }

    /// (Re)inicia o servidor. Uma falha fica registrada no status, sem encerrar o app.
    pub async fn start(&mut self, lan_access: bool) {
        self.stop().await;

        let host = if lan_access {
            Ipv4Addr::UNSPECIFIED
        } else {
            Ipv4Addr::LOCALHOST
        };
        let mut status = ServerStatus {
            port: self.port,
            lan_access,
            ..Default::default()
        };

        match TcpListener::bind((host, self.port)).await {
            Ok(listener) => {
                let (shutdown, signal) = watch::channel(false);
                let task = tokio::spawn(ws::serve(listener, self.core.clone(), signal));
                self.running = Some((shutdown, task));
                status.listening = true;
                if lan_access {
                    status.addresses = lan_addresses();
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
                status.error = Some(format!(
                    "A porta {} já está em uso. Feche o outro programa ou defina OBTTER_PORT.",
                    self.port
                ));
            }
            Err(error) => status.error = Some(format!("Falha ao abrir o servidor: {error}")),
        }

        self.core.lock().unwrap().set_server_status(status);
    }

    async fn stop(&mut self) {
        if let Some((shutdown, task)) = self.running.take() {
            let _ = shutdown.send(true);
            let _ = task.await;
        }
    }
}

fn lan_addresses() -> Vec<String> {
    local_ip_address::list_afinet_netifas()
        .unwrap_or_default()
        .into_iter()
        // Interfaces virtuais não servem para um aparelho alcançar esta máquina.
        .filter(|(name, ip)| ip.is_ipv4() && !ip.is_loopback() && !is_virtual(name))
        .map(|(interface, ip)| format!("{ip} ({interface})"))
        .collect()
}

fn is_virtual(interface: &str) -> bool {
    interface == "lo"
        || ["docker", "br-", "veth", "virbr"]
            .iter()
            .any(|prefix| interface.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn busy_port_is_reported_and_a_free_one_recovers() {
        let busy = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = busy.local_addr().unwrap().port();
        let core = Arc::new(Mutex::new(Core::default()));
        let mut server = Server::new(core.clone(), port);

        server.start(false).await;
        let status = core.lock().unwrap().server_status().clone();
        assert!(!status.listening);
        assert!(status.error.unwrap().contains("em uso"));

        drop(busy);
        server.start(false).await;
        assert!(core.lock().unwrap().server_status().listening);
        server.stop().await;
    }
}
