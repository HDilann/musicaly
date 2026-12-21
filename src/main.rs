#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod config;
mod error;
mod library;
mod os;
mod ui;

use std::path::PathBuf;

use iced::{window, Size};

use crate::app::MusicalyApp;
use crate::config::AppConfig;
use crate::os::single_instance::{acquire_or_forward, spawn_ipc_listener, InstanceState};

fn init_logging() {
    let _ = AppConfig::ensure_dirs();
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .init();
}

fn main() -> iced::Result {
    init_logging();

    let cli_path: Option<PathBuf> = std::env::args().nth(1).map(PathBuf::from);

    // Ensure single running instance and forward Open With file arguments.
    let _guard = match acquire_or_forward(cli_path.as_ref()) {
        InstanceState::Primary(guard) => guard,
        InstanceState::Secondary => return Ok(()),
    };

    let ipc_rx = spawn_ipc_listener();
    let cfg = AppConfig::load();
    let win_size = Size::new(cfg.window.width.max(680.0), cfg.window.height.max(480.0));

    iced::application("musicaly", MusicalyApp::update, MusicalyApp::view)
        .subscription(MusicalyApp::subscription)
        .theme(MusicalyApp::theme)
        .antialiasing(true)
        .window(window::Settings {
            size: win_size,
            min_size: Some(Size::new(680.0, 480.0)),
            decorations: false,
            transparent: false,
            resizable: true,
            ..Default::default()
        })
        .run_with(move || MusicalyApp::new(cli_path, ipc_rx))
}
