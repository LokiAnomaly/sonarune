//! Sonarune's native interface: Slint on top of `sonarune-core`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod backend;
mod care;
mod convert;
mod covers;
mod desktop;
mod eq;
mod errors;
mod extras;
mod history;
mod i18n;
mod keys;
mod listening;
mod look;
mod mini;
mod names;
mod overlay;
mod pages;
mod palette;
mod player;
mod playlists;
mod plays;
mod report;
mod selection;
mod settings;
mod smart;
mod sonic;
mod sync;
mod taskbar;
mod ui;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use slint::{ComponentHandle, Weak};

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let runtime = tokio::runtime::Runtime::new()?;
    // The core's tasks run on the same runtime as ours.
    sonarune_core::rt::set(runtime.handle().clone());
    tracing_subscriber::fmt()
        .with_writer(sonarune_core::diagnostics::writer())
        .with_ansi(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                "info,sonarune_slint=debug,sonarune_core=debug,rustls_platform_verifier=off".into()
            }),
        )
        .init();

    // Before the database opens: a second launch only wakes the first.
    let (data_dir, _) = backend::directories()?;
    let Some(instance) = desktop::claim(&data_dir)? else {
        return Ok(());
    };

    let window = MainWindow::new()?;
    desktop::follow_menu_theme();
    let tray = Tray::new()?;
    ui::install(&window, &tray);
    actions::wire(&window);
    desktop::wire(&window, &tray);
    window.show()?;
    let show_requests = slint::Timer::default();
    instance.watch(&show_requests);

    let failure: Rc<RefCell<Option<String>>> = Rc::default();
    start_backend(window.as_weak(), failure.clone(), 0);
    // Not `run`: a window closed to the tray must not end the program.
    slint::run_event_loop_until_quit()?;
    backend::shutdown();
    match failure.take() {
        Some(error) => Err(error.into()),
        None => Ok(()),
    }
}

/// Start the backend once the window exists, which the media keys on Windows
/// need. After a second without one it starts anyway.
fn start_backend(window: Weak<MainWindow>, failure: Rc<RefCell<Option<String>>>, attempt: u32) {
    slint::Timer::single_shot(Duration::from_millis(20), move || {
        let Some(shown) = window.upgrade() else {
            return;
        };
        if !desktop::window_exists(&shown) && attempt < 50 {
            return start_backend(window, failure, attempt + 1);
        }
        if let Err(error) = backend::start(desktop::media_window(&shown)) {
            tracing::error!("cannot start: {error}");
            failure.replace(Some(error.to_string()));
            return desktop::quit();
        }
        taskbar::setup(desktop::media_window(&shown));
        let store = &backend::core().state.store;
        if sonarune_core::desktop::load(store).start_minimized {
            let _ = shown.hide();
        }
    });
}
