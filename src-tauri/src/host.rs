//! The core's events and requests, served by Tauri.

use std::path::PathBuf;

use sonarune_core::events::{Event, Host};
use tauri::{AppHandle, Emitter, Manager};

pub struct TauriHost(pub AppHandle);

impl Host for TauriHost {
    fn emit(&self, event: Event<'_>) {
        let _ = self.0.emit(event.name(), &event);
        // The tray and the taskbar follow the player like the UI does.
        if let Event::PlayerState(state) = event {
            crate::tray::update_player(&self.0, state);
            crate::taskbar::update(&self.0, state);
        }
    }

    fn app_state(&self) -> Option<&crate::AppState> {
        self.0.try_state::<crate::AppState>().map(|s| s.inner())
    }

    fn cover_changed(&self, cover: Option<PathBuf>) {
        crate::taskbar::set_cover(&self.0, cover);
    }
}
