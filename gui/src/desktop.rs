//! What makes the window a desktop app: one instance, the tray icon, closing
//! to the tray and the window handle the media keys need.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::Duration;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use slint::{ComponentHandle, Timer, TimerMode};
use sonarune_core::desktop::CloseBehavior;

use crate::ui::ui;
use crate::{i18n, MainWindow, Tray};

const LOCK_FILE: &str = "instance.lock";
/// A second launch leaves this behind and exits; the first one shows itself.
const SHOW_FILE: &str = "show-request";

/// The running instance's claim on the data directory, held until it exits.
pub struct Instance {
    _lock: Option<File>,
    show_request: PathBuf,
}

/// `None` when another instance has the directory; it has been asked to come
/// to the front. Two of them would be two players under one device id.
pub fn claim(data_dir: &Path) -> std::io::Result<Option<Instance>> {
    std::fs::create_dir_all(data_dir)?;
    let show_request = data_dir.join(SHOW_FILE);
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data_dir.join(LOCK_FILE))?;
    let lock = match lock.try_lock() {
        Ok(()) => Some(lock),
        Err(TryLockError::WouldBlock) => {
            std::fs::write(show_request, [])?;
            return Ok(None);
        }
        // A file system without locks: better two instances than none.
        Err(TryLockError::Error(e)) => {
            tracing::warn!("cannot lock the data directory: {e}");
            None
        }
    };
    let _ = std::fs::remove_file(&show_request);
    Ok(Some(Instance {
        _lock: lock,
        show_request,
    }))
}

impl Instance {
    /// Show the window when a later launch asks for it.
    pub fn watch(&self, timer: &Timer) {
        let request = self.show_request.clone();
        timer.start(TimerMode::Repeated, Duration::from_millis(400), move || {
            if std::fs::remove_file(&request).is_ok() {
                show(&ui().window());
            }
        });
    }
}

pub fn show(window: &MainWindow) {
    if let Err(e) = window.show() {
        tracing::warn!("cannot show the window: {e}");
    }
    window.window().set_minimized(false);
}

/// The window exists only once the event loop has run a turn.
pub fn window_exists(window: &MainWindow) -> bool {
    window.window().window_handle().window_handle().is_ok()
}

/// Windows 11's Mica behind the window. Elsewhere and before build 22621 the
/// call does nothing.
#[cfg(windows)]
pub fn set_mica(window: &MainWindow, mica: bool, light: bool) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    };
    let Some(hwnd) = media_window(window) else {
        return;
    };
    // The window has to exist; DWMSBT_MAINWINDOW is 2, DWMSBT_NONE is 1.
    for (attribute, value) in [
        (DWMWA_USE_IMMERSIVE_DARK_MODE, i32::from(!light)),
        (DWMWA_SYSTEMBACKDROP_TYPE, if mica { 2 } else { 1 }),
    ] {
        // SAFETY: a live window handle, and a value of the size passed.
        unsafe {
            DwmSetWindowAttribute(
                hwnd as _,
                attribute as u32,
                std::ptr::from_ref(&value).cast(),
                std::mem::size_of_val(&value) as u32,
            );
        }
    }
}

/// The handle SMTC hangs off. Only Windows has one the player wants.
pub fn media_window(window: &MainWindow) -> Option<isize> {
    match window
        .window()
        .window_handle()
        .window_handle()
        .ok()?
        .as_raw()
    {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

fn close_behavior() -> CloseBehavior {
    crate::backend::try_core()
        .map(|core| sonarune_core::desktop::load(&core.state.store).close_behavior)
        .unwrap_or_default()
}

pub fn quit() {
    let _ = slint::quit_event_loop();
}

/// Closing hides to the tray or quits, as the setting says.
pub fn wire(window: &MainWindow, tray: &Tray) {
    window.window().on_close_requested(|| {
        if close_behavior() != CloseBehavior::Tray {
            quit();
        }
        slint::CloseRequestResponse::HideWindow
    });
    let weak = window.as_weak();
    tray.on_show_window(move || {
        if let Some(window) = weak.upgrade() {
            show(&window);
        }
    });
    tray.on_player(|what| {
        if crate::backend::try_core().is_some() {
            ui().transport(&what);
        }
    });
    tray.on_quit(quit);
}

/// The tray is a component of its own and does not see the window's `Tr`.
pub fn label_tray(tray: &Tray) {
    tray.set_show_label(i18n::t("tray_show").into());
    tray.set_play_label(format!("{} / {}", i18n::t("player_play"), i18n::t("player_pause")).into());
    tray.set_previous_label(i18n::t("player_previous").into());
    tray.set_next_label(i18n::t("player_next").into());
    tray.set_quit_label(i18n::t("tray_quit").into());
}

#[cfg(test)]
mod tests {
    use super::{claim, SHOW_FILE};

    #[test]
    fn a_second_launch_asks_the_first_to_show() {
        let dir = std::env::temp_dir().join(format!("sonarune-instance-{}", std::process::id()));
        let first = claim(&dir).unwrap().expect("nothing holds it yet");
        assert!(claim(&dir).unwrap().is_none());
        assert!(dir.join(SHOW_FILE).exists());
        drop(first);
        assert!(claim(&dir).unwrap().is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
