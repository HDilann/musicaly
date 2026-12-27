#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod config;
mod diagnostics;
mod error;
mod library;
mod os;
mod ui;

use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::sync::Mutex;

use iced::{window, Size};

use crate::app::MusicalyApp;
use crate::config::AppConfig;
use crate::os::single_instance::{acquire_or_forward, spawn_ipc_listener, InstanceState};

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = format!("PANIC: {info}");
        diagnostics::crash_log(&msg);
        tracing::error!("{msg}");
        diagnostics::show_error_dialog("musicaly — Crash Report", &msg);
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
    diagnostics::breadcrumb("main entered");
    install_panic_hook();

    init_logging();
    diagnostics::breadcrumb("tracing initialized");

    tracing::info!("Starting musicaly v{}", env!("CARGO_PKG_VERSION"));

    let cli_path: Option<PathBuf> = std::env::args().nth(1).map(PathBuf::from);
    diagnostics::breadcrumb(&format!(
        "cli args parsed: has_path={}",
        cli_path.is_some()
    ));

    // Ensure single running instance and forward Open With file arguments.
    let _guard = match acquire_or_forward(cli_path.as_ref()) {
        InstanceState::Primary(guard) => guard,
        InstanceState::Secondary => {
            diagnostics::breadcrumb("exiting as secondary instance (ERROR_ALREADY_EXISTS)");
            return Ok(());
        }
    };

    let ipc_rx = spawn_ipc_listener();
    let cfg = AppConfig::load();
    diagnostics::breadcrumb("config loaded");

    let win_size = Size::new(cfg.window.width.max(720.0), cfg.window.height.max(520.0));
    let win_position = match (cfg.window.x, cfg.window.y) {
        (Some(x), Some(y))
            if os::window::is_rect_on_any_monitor(x, y, win_size.width, win_size.height) =>
        {
            window::Position::Specific(iced::Point::new(x, y))
        }
        _ => window::Position::Centered,
    };
    diagnostics::breadcrumb(&format!(
        "starting iced window ({}x{}, maximized={}, WGPU_BACKEND={})",
        win_size.width,
        win_size.height,
        cfg.window.maximized,
        std::env::var("WGPU_BACKEND").unwrap_or_else(|_| "default".into())
    ));

    let result = iced::application("musicaly", MusicalyApp::update, MusicalyApp::view)
        .subscription(MusicalyApp::subscription)
        .theme(MusicalyApp::theme)
        .antialiasing(true)
        .window(window::Settings {
            size: win_size,
            position: win_position,
            // Win32 WM_GETMINMAXINFO enforces 720x520 in normal mode while allowing 420x92 Mini Player.
            min_size: Some(Size::new(380.0, 84.0)),
            decorations: false,
            transparent: false,
            resizable: true,
            ..Default::default()
        })
        .run_with(move || MusicalyApp::new(cli_path, ipc_rx));

    if let Err(ref err) = result {
        let msg = format!("FATAL startup/runtime error: {err:?}");
        diagnostics::crash_log(&msg);
        tracing::error!("{msg}");
        diagnostics::show_error_dialog("musicaly — Startup Error", &msg);
    }

    result
}
