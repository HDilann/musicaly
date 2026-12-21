use std::sync::mpsc;

use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    TogglePlay,
    Next,
    Previous,
    Quit,
}

pub struct TrayController {
    _tray: TrayIcon,
    rx: mpsc::Receiver<TrayAction>,
}

impl TrayController {
    pub fn new() -> Option<Self> {
        let menu = Menu::new();
        let show_item = MenuItem::with_id(MenuId::new("show"), "Open musicaly", true, None);
        let toggle_item =
            MenuItem::with_id(MenuId::new("toggle"), "Play / Pause", true, None);
        let next_item = MenuItem::with_id(MenuId::new("next"), "Next Track", true, None);
        let prev_item = MenuItem::with_id(MenuId::new("prev"), "Previous Track", true, None);
        let quit_item = MenuItem::with_id(MenuId::new("quit"), "Quit", true, None);

        let _ = menu.append(&show_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&toggle_item);
        let _ = menu.append(&next_item);
        let _ = menu.append(&prev_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        // Simple crisp 16x16 white-on-charcoal RGBA icon fallback for the tray.
        let icon = build_fallback_tray_icon()?;

        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("musicaly")
            .with_icon(icon)
            .build()
            .map_err(|err| tracing::warn!("Failed to build tray icon: {err}"))
            .ok()?;

        let (tx, rx) = mpsc::channel::<TrayAction>();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let action = match event.id.0.as_str() {
                "show" => Some(TrayAction::Show),
                "toggle" => Some(TrayAction::TogglePlay),
                "next" => Some(TrayAction::Next),
                "prev" => Some(TrayAction::Previous),
                "quit" => Some(TrayAction::Quit),
                _ => None,
            };
            if let Some(a) = action {
                let _ = tx.send(a);
            }
        }));

        Some(Self { _tray: tray, rx })
    }

    pub fn try_recv(&self) -> Option<TrayAction> {
        self.rx.try_recv().ok()
    }
}

fn build_fallback_tray_icon() -> Option<Icon> {
    let size: u32 = 16;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            let dx = x as f32 - 7.5;
            let dy = y as f32 - 7.5;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= 7.5 {
                // Dark squircle/circle backdrop
                rgba[idx] = 28;
                rgba[idx + 1] = 26;
                rgba[idx + 2] = 28;
                rgba[idx + 3] = 255;
            }
            // Minimalist "m" waveform bars
            let in_bar1 = (x == 4 || x == 5) && (5..=11).contains(&y);
            let in_bar2 = (x == 7 || x == 8) && (4..=12).contains(&y);
            let in_bar3 = (x == 10 || x == 11) && (6..=10).contains(&y);
            if in_bar1 || in_bar2 || in_bar3 {
                rgba[idx] = 255;
                rgba[idx + 1] = 255;
                rgba[idx + 2] = 255;
                rgba[idx + 3] = 255;
            }
        }
    }
    Icon::from_rgba(rgba, size, size).ok()
}
