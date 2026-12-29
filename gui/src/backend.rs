//! The core's state, built the way the WebView shell builds it
//! (`src-tauri/src/lib.rs`), and the bridge for its events.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use sonarune_core::cache::CoverCache;
use sonarune_core::download::DownloadManager;
use sonarune_core::events::{Event, Host, HostRef};
use sonarune_core::{commands, desktop, library_watch, player, sonic_scan, AppState};

use crate::ui::{on_ui, spawn};

/// Deliberately not the WebView app's identifier: while both exist they must
/// not share a database, a device id or credentials, or running them side by
/// side gives two players under one session. The cutover release changes this
/// to `io.sonarune.app` to take the existing data over.
const IDENTIFIER: &str = "io.sonarune.app.slint";

pub struct Core {
    pub state: AppState,
    pub downloads: DownloadManager,
    pub covers: CoverCache,
}

static CORE: OnceLock<Core> = OnceLock::new();

/// For what can run before [`start`]: the window can be closed by then.
pub fn try_core() -> Option<&'static Core> {
    CORE.get()
}

pub fn core() -> &'static Core {
    CORE.get()
        .expect("the backend starts before any callback can run")
}

struct SlintHost;

impl Host for SlintHost {
    // Called from the player thread and from async tasks: copy what the UI
    // needs and hand it to the event loop.
    fn emit(&self, event: Event<'_>) {
        match event {
            Event::PlayerState(state) => {
                let state = state.clone();
                on_ui(move |ui| ui.player_state(state));
            }
            Event::PlayerQueue(queue) => {
                let queue = queue.clone();
                on_ui(move |ui| ui.queue_changed(queue));
            }
            Event::PlayerQueueIndex(position) => {
                let (revision, index) = (position.revision, position.index);
                on_ui(move |ui| ui.queue_index(revision, index));
            }
            Event::PlayerError(error) => {
                // The WebView maps these to translated sentences
                // (lib/playerErrors.ts); here the report goes through as is.
                let text = serde_json::to_string(error).unwrap_or_default();
                on_ui(move |ui| ui.player_error(&text));
            }
            Event::SessionEnded(ended) => {
                let ended = ended.clone();
                on_ui(move |ui| ui.session_ended(ended));
            }
            Event::DownloadState(_) | Event::DownloadChanged(_) => {
                on_ui(|ui| ui.downloads_changed());
            }
            Event::LibraryChanged(_) => on_ui(|ui| ui.library_changed()),
            Event::SonicScan(status) => {
                let status = status.clone();
                on_ui(move |ui| ui.sonic_progress(status));
            }
            Event::PlayerWaveform(waveform) => {
                let item = waveform.item_id.to_string();
                let peaks = waveform.peaks.to_vec();
                on_ui(move |ui| ui.waveform_ready(&item, &peaks));
            }
            _ => {}
        }
    }

    fn app_state(&self) -> Option<&AppState> {
        CORE.get().map(|core| &core.state)
    }
}

fn directory(base: Option<PathBuf>) -> Result<PathBuf, String> {
    Ok(base.ok_or("no per-user data directory")?.join(IDENTIFIER))
}

/// The data and cache directories. SONARUNE_SLINT_DATA moves both, for
/// development and tests.
pub fn directories() -> Result<(PathBuf, PathBuf), String> {
    Ok(match std::env::var_os("SONARUNE_SLINT_DATA") {
        Some(dir) => (PathBuf::from(&dir), PathBuf::from(dir).join("cache")),
        None => (directory(dirs::data_dir())?, directory(dirs::cache_dir())?),
    })
}

pub fn start(media_window: Option<isize>) -> Result<(), Box<dyn std::error::Error>> {
    let (data_dir, cache_dir) = directories()?;
    commands::init_keyring_service(IDENTIFIER);
    let (store, recovery) = sonarune_core::db_recovery::open(&data_dir);
    let store = Arc::new(store);
    let host: HostRef = Arc::new(SlintHost);
    let session: player::SharedSession = Arc::new(tokio::sync::RwLock::new(None));
    let desktop_settings = desktop::load(&store);
    let downloads_dir = dirs::audio_dir()
        .map(|dir| dir.join("Sonarune"))
        .unwrap_or_else(|| data_dir.join("downloads"));

    // The player and the watchers need the runtime.
    let handle = sonarune_core::rt::spawn({
        let host = host.clone();
        let session = session.clone();
        async move {
            let downloads = DownloadManager::new(host.clone(), session.clone(), downloads_dir)?;
            let cover_dir = cache_dir.join("covers");
            let covers = CoverCache::new(cover_dir.clone(), desktop_settings.cover_cache_limit_mb)?;
            covers.schedule_eviction();
            // MPRIS on Linux needs no window handle, SMTC on Windows does.
            let player = player::spawn(
                host.clone(),
                store.clone(),
                session.clone(),
                media_window,
                cover_dir,
            );
            let library_watch = library_watch::spawn(host.clone(), session.clone());
            let sonic_scan = sonic_scan::spawn(host.clone(), session.clone(), store.clone());
            Ok::<_, sonarune_core::error::AppError>(Core {
                state: AppState {
                    store,
                    session,
                    player,
                    library_watch,
                    sonic_scan,
                    relogin_gate: Arc::new(tokio::sync::Mutex::new(())),
                    relogin_blocked: Arc::new(std::sync::atomic::AtomicBool::new(false)),
                    session_notice: commands::SessionNotice::new(host.clone()),
                    restore_gate: Arc::new(tokio::sync::Mutex::new(())),
                },
                downloads,
                covers,
            })
        }
    });
    let core_value = sonarune_core::rt::block_on(handle)??;
    let _ = CORE.set(core_value);

    let state = &core().state;
    if let Some(queue) = player::load_persisted_queue(&state.store) {
        let _ = state
            .player
            .send(player::PlayerCommand::RestoreQueue(queue));
    }
    let reset = recovery.0;
    on_ui(move |ui| ui.started(reset));
    spawn(commands::restore_stored_session(state), |ui, restored| {
        ui.restored(restored)
    });
    Ok(())
}

pub fn shutdown() {
    if let Some(core) = CORE.get() {
        core.state.player.shutdown(Duration::from_millis(2500));
        core.downloads.cancel_all();
    }
}
