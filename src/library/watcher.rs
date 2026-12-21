use std::path::PathBuf;
use std::sync::mpsc;

use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};

pub struct LibraryWatcher {
    _watcher: RecommendedWatcher,
    rx: mpsc::Receiver<PathBuf>,
}

impl LibraryWatcher {
    pub fn start(folders: &[PathBuf]) -> Option<Self> {
        let (tx, rx) = mpsc::channel::<PathBuf>();
        let mut watcher = RecommendedWatcher::new(
            move |res: Result<Event, notify::Error>| {
                if let Ok(event) = res {
                    for path in event.paths {
                        let _ = tx.send(path);
                    }
                }
            },
            Config::default(),
        )
        .ok()?;

        for folder in folders {
            if folder.exists() {
                let _ = watcher.watch(folder, RecursiveMode::Recursive);
            }
        }

        Some(Self {
            _watcher: watcher,
            rx,
        })
    }

    pub fn try_recv_change(&self) -> Option<PathBuf> {
        self.rx.try_recv().ok()
    }
}
