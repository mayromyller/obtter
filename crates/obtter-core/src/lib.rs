//! Núcleo do obtter: recebe os eventos do SDK e guarda o estado, sem depender do Tauri.

pub mod capture;
pub mod core;
mod delta;
pub mod devices;
pub mod logs;
pub mod network;
pub mod performance;
pub mod protocol;
pub mod query;
pub mod server;
pub mod text;
