//! Sonarune's backend: Jellyfin client, audio engine, storage and commands.
//! It knows nothing about the GUI; a shell implements [`events::Host`].

pub mod api;
pub mod audio_devices;
pub mod audio_profiles;
pub mod cache;
pub mod commands;
pub mod commands_discover;
pub mod commands_library;
pub mod commands_metadata;
pub mod commands_sonic;
pub mod commands_visualizer;
pub mod credentials;
pub mod db_recovery;
pub mod desktop;
pub mod diagnostics;
pub mod download;
pub mod error;
pub mod events;
pub mod handover;
pub mod history;
pub mod identity;
pub mod legacy;
pub mod library_watch;
pub mod lyrics_online;
pub mod pcm;
pub mod player;
pub mod rt;
pub mod sonic;
pub mod sonic_scan;
pub mod store;
pub mod system_proxy;
pub mod tls;

use std::sync::Arc;

pub struct AppState {
    pub store: Arc<store::Store>,
    pub session: player::SharedSession,
    pub player: player::PlayerHandle,
    pub library_watch: library_watch::LibraryWatchHandle,
    /// Background analysis of the library for sonic similarity.
    pub sonic_scan: sonic_scan::ScanHandle,
    /// Serializes automatic re-login. The app fires many commands at once
    /// (home rows, search, images), so an expired token produces a burst of
    /// 401s; without this every one of them would start its own login.
    pub relogin_gate: Arc<tokio::sync::Mutex<()>>,
    /// Set when a re-login was rejected by the server (as opposed to failing
    /// on the network). Stops the retry loop from hammering `/Users/
    /// AuthenticateByName` with a password the server no longer accepts, which
    /// can trip Jellyfin's brute-force lockout on the user's own account.
    pub relogin_blocked: Arc<std::sync::atomic::AtomicBool>,
    /// Tells the UI when the backend ends a session on its own
    /// (`session:ended`), e.g. after the server refused the stored password.
    pub session_notice: commands::SessionNotice,
    /// Serializes restoring the stored session: Rust does it at startup, and
    /// every window asks again (`commands::restore_stored_session`).
    pub restore_gate: Arc<tokio::sync::Mutex<()>>,
}
