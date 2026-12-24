//! Núcleo do obtter: recebe os eventos do SDK e guarda o estado, sem depender do Tauri.

pub mod core;
mod delta;
mod devices;
mod logs;
pub mod network;
mod performance;
mod protocol;
pub mod server;
mod text;
