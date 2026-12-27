//! Sonarune's native interface: Slint on top of `sonarune-core`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod backend;
mod convert;
mod covers;
mod i18n;
mod pages;
mod player;
mod settings;
mod ui;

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

    let window = MainWindow::new()?;
    ui::install(&window);
    actions::wire(&window);
    backend::start()?;

    window.run()?;
    backend::shutdown();
    Ok(())
}
