#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod config;
mod error;
mod library;
mod os;
mod ui;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use iced::{window, Size};

use crate::app::MusicalyApp;
use crate::config::AppConfig;
use crate::os::single_instance::{acquire_or_forward, spawn_ipc_listener, InstanceState};

fn write_crash_log(message: &str) {
    let _ = AppConfig::ensure_dirs();
    let crash_path = AppConfig::logs_dir().join("crash.log");
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(crash_path) {
        let _ = writeln!(file, "{message}");
        let _ = file.flush();
    }
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = format!("PANIC: {info}");
        write_crash_log(&msg);
        tracing::error!("{msg}");
        default_hook(info);
    }));
}

fn init_logging() {
    let _ = AppConfig::ensure_dirs();
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));

    let log_path = AppConfig::logs_dir().join("musicaly.log");
    let file_res = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .or_else(|_| {
            let _ = fs::create_dir_all(AppConfig::logs_dir());
            OpenOptions::new().create(true).append(true).open(&log_path)
        });

    if let Ok(file) = file_res {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(false)
            .with_ansi(false)
            .with_writer(Mutex::new(file))
            .try_init();
    } else {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(false)
            .try_init();
    }
}

fn main() -> iced::Result {
    init_logging();
    install_panic_hook();

    tracing::info!("Starting musicaly v{}", env!("CARGO_PKG_VERSION"));

    let cli_path: Option<PathBuf> = std::env::args().nth(1).map(PathBuf::from);

    // Ensure single running instance and forward Open With file arguments.
    let _guard = match acquire_or_forward(cli_path.as_ref()) {
        InstanceState::Primary(guard) => guard,
        InstanceState::Secondary => return Ok(()),
    };

    let ipc_rx = spawn_ipc_listener();
    let cfg = AppConfig::load();
    let win_size = Size::new(cfg.window.width.max(680.0), cfg.window.height.max(480.0));

    let result = iced::application("musicaly", MusicalyApp::update, MusicalyApp::view)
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
        .run_with(move || MusicalyApp::new(cli_path, ipc_rx));

    if let Err(ref err) = result {
        let msg = format!("FATAL startup/runtime error: {err:?}");
        write_crash_log(&msg);
        tracing::error!("{msg}");
    }

    result
}
