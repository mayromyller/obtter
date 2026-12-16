mod core;
mod delta;
mod devices;
mod logs;
mod network;
mod performance;
mod protocol;
mod server;
mod text;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::ipc::Channel;
use tauri::{Manager, State};

use crate::core::{Core, UiBatch};
use crate::network::store::Entry;
use crate::server::{Server, DEFAULT_PORT};

const FLUSH_EVERY: Duration = Duration::from_millis(100);

struct App {
    core: Arc<Mutex<Core>>,
    subscriber: Arc<Mutex<Option<Channel<UiBatch>>>>,
    server: tokio::sync::Mutex<Server>,
}

// `core` fica travado durante o envio para o snapshot nunca ultrapassar um lote.
#[tauri::command]
fn subscribe(app: State<'_, App>, channel: Channel<UiBatch>) -> Result<(), String> {
    let mut core = app.core.lock().unwrap();
    channel.send(core.snapshot()).map_err(|e| e.to_string())?;
    *app.subscriber.lock().unwrap() = Some(channel);
    Ok(())
}

#[tauri::command]
fn get_detail(app: State<'_, App>, seq: u64) -> Option<Entry> {
    app.core.lock().unwrap().network.get(seq).cloned()
}

#[tauri::command]
fn clear_network(app: State<'_, App>, device_id: Option<String>) {
    app.core.lock().unwrap().clear_network(device_id.as_deref());
}

#[tauri::command]
fn clear_performance(app: State<'_, App>, device_id: Option<String>) {
    app.core
        .lock()
        .unwrap()
        .clear_performance(device_id.as_deref());
}

#[tauri::command]
fn clear_logs(app: State<'_, App>, device_id: Option<String>) {
    app.core.lock().unwrap().clear_logs(device_id.as_deref());
}

#[tauri::command]
async fn set_lan_access(app: State<'_, App>, enabled: bool) -> Result<(), String> {
    let mut server = app.server.lock().await;
    if app.core.lock().unwrap().server_status().lan_access != enabled {
        server.start(enabled).await;
    }
    Ok(())
}

fn port_from_env() -> u16 {
    std::env::var("OBTTER_PORT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_PORT)
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|tauri_app| {
            let core = Arc::new(Mutex::new(Core::default()));
            let subscriber: Arc<Mutex<Option<Channel<UiBatch>>>> = Arc::default();
            tauri_app.manage(App {
                core: core.clone(),
                subscriber: subscriber.clone(),
                server: tokio::sync::Mutex::new(Server::new(core.clone(), port_from_env())),
            });

            let handle = tauri_app.handle().clone();
            tauri::async_runtime::spawn(async move {
                handle.state::<App>().server.lock().await.start(false).await;
            });

            tauri::async_runtime::spawn(async move {
                let mut tick = tokio::time::interval(FLUSH_EVERY);
                loop {
                    tick.tick().await;
                    let mut core = core.lock().unwrap();
                    let subscriber = subscriber.lock().unwrap();
                    // Sem assinante, as mudanças esperam o próximo snapshot.
                    if let Some(channel) = subscriber.as_ref() {
                        if let Some(batch) = core.flush() {
                            let _ = channel.send(batch);
                        }
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            subscribe,
            get_detail,
            clear_network,
            clear_performance,
            clear_logs,
            set_lan_access
        ])
        .run(tauri::generate_context!())
        .expect("falha ao iniciar o obtter");
}
