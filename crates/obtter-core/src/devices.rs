//! Registro de dispositivos e das conexões abertas. Compartilhado entre funcionalidades.

use std::collections::HashMap;

use serde::Serialize;

use crate::protocol::{Hello, NativeLogsStatus};

pub type ConnId = u64;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: Option<String>,
    pub platform: Option<String>,
    pub os_version: Option<String>,
    pub app_name: Option<String>,
    pub sdk: Option<String>,
    pub connected: bool,
    /// Eventos que o SDK descartou por falta de conexão.
    pub dropped: u64,
    /// Captura de logs nativos informada pelo SDK nesta sessão. `None`: SDK sem logs nativos.
    pub native_logs: Option<NativeLogsStatus>,
    /// Linhas de log que o buffer nativo do SDK descartou.
    pub logs_dropped: u64,
    /// Id enviado pelo SDK no carregamento mais recente do app.
    #[serde(skip)]
    session: String,
}

/// O que um `hello` representou para o dispositivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrival {
    New,
    /// A mesma execução do JS voltou a conectar.
    Reconnected,
    /// Outra execução do JS: reload ou app reaberto.
    Restarted,
}

#[derive(Default)]
pub struct Registry {
    devices: Vec<Device>,
    /// Conexão → id do dispositivo, depois do `hello`.
    connections: HashMap<ConnId, String>,
}

impl Registry {
    pub fn list(&self) -> Vec<Device> {
        self.devices.clone()
    }

    pub fn all(&self) -> &[Device] {
        &self.devices
    }

    pub fn device_of(&self, conn: ConnId) -> Option<&str> {
        self.connections.get(&conn).map(String::as_str)
    }

    /// O SDK gera um id a cada carregamento. Um reload é reconhecido por um
    /// dispositivo desconectado com a mesma plataforma, nome e app.
    pub fn hello(&mut self, conn: ConnId, hello: Hello) -> Arrival {
        let session = hello
            .device
            .id
            .filter(|id| !id.is_empty())
            .unwrap_or_else(|| format!("device-{conn}"));

        let known = self
            .devices
            .iter()
            .position(|d| d.session == session)
            .or_else(|| {
                self.devices.iter().position(|d| {
                    !d.connected
                        && d.platform == hello.device.platform
                        && d.name == hello.device.name
                        && d.app_name == hello.app.name
                })
            });
        let arrival = match known {
            None => Arrival::New,
            Some(index) if self.devices[index].session == session => Arrival::Reconnected,
            Some(_) => Arrival::Restarted,
        };
        let index = known.unwrap_or_else(|| {
            let id = self.unused_id(&session);
            self.devices.push(Device {
                id,
                name: None,
                platform: None,
                os_version: None,
                app_name: None,
                sdk: None,
                connected: true,
                dropped: 0,
                native_logs: None,
                logs_dropped: 0,
                session: String::new(),
            });
            self.devices.len() - 1
        });

        let device = &mut self.devices[index];
        device.session = session;
        device.name = hello.device.name;
        device.platform = hello.device.platform;
        device.os_version = hello.device.os_version;
        device.app_name = hello.app.name;
        device.sdk = hello.sdk.name.map(|name| match hello.sdk.version {
            Some(version) => format!("{name} {version}"),
            None => name,
        });
        device.connected = true;
        // O SDK informa de novo logo depois do `hello`; até lá, não se sabe.
        device.native_logs = None;
        self.connections.insert(conn, device.id.clone());
        arrival
    }

    /// O id fica com a sessão que criou o dispositivo; depois de um reload ele
    /// guarda outra. Se essa sessão antiga voltar enquanto ele está conectado,
    /// o novo dispositivo precisa de outro id.
    fn unused_id(&self, session: &str) -> String {
        let taken = |id: &str| self.devices.iter().any(|d| d.id == id);
        if !taken(session) {
            return session.to_string();
        }
        (2..)
            .map(|n| format!("{session}-{n}"))
            .find(|id| !taken(id))
            .expect("sempre há um id livre")
    }

    fn device_mut(&mut self, conn: ConnId) -> Option<&mut Device> {
        let id = self.connections.get(&conn)?;
        self.devices.iter_mut().find(|d| &d.id == id)
    }

    pub fn dropped(&mut self, conn: ConnId, count: u64) -> bool {
        self.device_mut(conn).map(|d| d.dropped += count).is_some()
    }

    pub fn logs_dropped(&mut self, conn: ConnId, count: u64) -> bool {
        self.device_mut(conn)
            .map(|d| d.logs_dropped += count)
            .is_some()
    }

    pub fn set_logs_status(&mut self, conn: ConnId, status: NativeLogsStatus) -> bool {
        self.device_mut(conn)
            .map(|d| d.native_logs = Some(status))
            .is_some()
    }

    /// Retorna o dispositivo que ficou sem nenhuma conexão, se houver.
    pub fn close(&mut self, conn: ConnId) -> Option<String> {
        let id = self.connections.remove(&conn)?;
        if self.connections.values().any(|other| *other == id) {
            return None;
        }
        if let Some(device) = self.devices.iter_mut().find(|d| d.id == id) {
            device.connected = false;
        }
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn hello(session: &str, name: &str) -> Hello {
        serde_json::from_value(json!({
            "protocol": 1,
            "sdk": { "name": "react-native", "version": "0.1.0" },
            "device": { "id": session, "name": name, "platform": "android" },
            "app": { "name": "Loja" }
        }))
        .unwrap()
    }

    #[test]
    fn a_reload_reuses_the_disconnected_device() {
        let mut registry = Registry::default();
        registry.hello(1, hello("s1", "Pixel"));
        registry.close(1);
        registry.hello(2, hello("s2", "Pixel"));
        let devices = registry.list();
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].id, "s1");
        assert!(devices[0].connected);
        assert_eq!(devices[0].sdk.as_deref(), Some("react-native 0.1.0"));
        assert_eq!(registry.device_of(2), Some("s1"));
    }

    #[test]
    fn reconnecting_the_same_session_keeps_the_device() {
        let mut registry = Registry::default();
        assert_eq!(registry.hello(1, hello("s1", "Pixel")), Arrival::New);
        registry.close(1);
        assert_eq!(registry.hello(2, hello("s2", "Pixel")), Arrival::Restarted);
        registry.close(2);
        assert_eq!(
            registry.hello(3, hello("s2", "Pixel")),
            Arrival::Reconnected
        );
        assert_eq!(registry.list().len(), 1);
    }

    #[test]
    fn two_connected_twins_stay_apart() {
        let mut registry = Registry::default();
        registry.hello(1, hello("s1", "Pixel"));
        registry.hello(2, hello("s2", "Pixel"));
        registry.hello(3, hello("s3", "Galaxy"));
        assert_eq!(registry.list().len(), 3);
    }

    #[test]
    fn an_old_session_returning_gets_its_own_id() {
        let mut registry = Registry::default();
        registry.hello(1, hello("s1", "Pixel"));
        registry.close(1);
        // Um reload reaproveita o dispositivo "s1", que passa a ter a sessão "s2".
        registry.hello(2, hello("s2", "Pixel"));
        // A sessão "s1" volta com "s2" ainda conectada.
        registry.hello(3, hello("s1", "Pixel"));
        let ids: Vec<_> = registry.list().into_iter().map(|d| d.id).collect();
        assert_eq!(ids, ["s1", "s1-2"]);
        assert_eq!(registry.device_of(3), Some("s1-2"));
    }

    #[test]
    fn stays_connected_while_a_newer_connection_exists() {
        let mut registry = Registry::default();
        registry.hello(1, hello("s1", "Pixel"));
        registry.hello(2, hello("s1", "Pixel"));
        assert_eq!(registry.close(1), None);
        assert!(registry.list()[0].connected);
        assert_eq!(registry.close(2).as_deref(), Some("s1"));
        assert!(!registry.list()[0].connected);
    }

    #[test]
    fn counts_dropped_events_per_device() {
        let mut registry = Registry::default();
        assert!(!registry.dropped(1, 5));
        registry.hello(1, hello("s1", "Pixel"));
        assert!(registry.dropped(1, 5));
        assert!(registry.dropped(1, 2));
        assert_eq!(registry.list()[0].dropped, 7);
    }

    #[test]
    fn logs_status_belongs_to_the_session_and_drops_add_up() {
        let mut registry = Registry::default();
        let status = NativeLogsStatus {
            capturing: true,
            reason: None,
        };
        assert!(!registry.set_logs_status(1, status.clone()));
        registry.hello(1, hello("s1", "Pixel"));
        assert!(registry.set_logs_status(1, status.clone()));
        assert!(registry.logs_dropped(1, 4));
        assert!(registry.logs_dropped(1, 1));
        assert_eq!(registry.list()[0].native_logs, Some(status));
        registry.close(1);
        // Um reload volta sem status até o SDK informar.
        registry.hello(2, hello("s2", "Pixel"));
        let device = &registry.list()[0];
        assert_eq!(device.native_logs, None);
        assert_eq!(device.logs_dropped, 5);
    }
}
