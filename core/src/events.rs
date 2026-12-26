//! How the core talks to whatever user interface sits on top of it.

use serde::Serialize;

use crate::audio_devices::AudioOutputFallbackEvent;
use crate::audio_profiles::ProfileAppliedEvent;
use crate::commands::SessionEnded;
use crate::download::{DownloadSnapshot, DownloadTask};
use crate::player::errors::PlayerErrorEvent;
use crate::player::{
    PlayerState, QueuePosition, QueueSnapshot, StreamBrokeOffEvent, TrackAnalysisInfo,
    WaveformEvent,
};
use crate::sonic_scan::ScanStatus;

/// Everything the core reports on its own. [`Event::name`] and the serialized
/// value are the wire format the Svelte UI listens for; a native UI can match
/// on the variants instead.
#[derive(Clone, Serialize)]
#[serde(untagged)]
pub enum Event<'a> {
    PlayerState(&'a PlayerState),
    PlayerQueue(&'a QueueSnapshot),
    PlayerQueueIndex(&'a QueuePosition),
    PlayerError(&'a PlayerErrorEvent),
    PlayerStreamBrokeOff(&'a StreamBrokeOffEvent<'a>),
    PlayerWaveform(&'a WaveformEvent<'a>),
    PlayerAnalysis(&'a TrackAnalysisInfo),
    AudioOutputFallback(&'a AudioOutputFallbackEvent),
    AudioProfileApplied(&'a ProfileAppliedEvent),
    HistoryChanged,
    SessionEnded(&'a SessionEnded),
    DownloadState(&'a DownloadSnapshot),
    DownloadChanged(&'a [DownloadTask]),
    LibrarySync(&'static str),
    LibraryChanged(u64),
    SonicScan(&'a ScanStatus),
}

impl Event<'_> {
    pub fn name(&self) -> &'static str {
        match self {
            Event::PlayerState(_) => "player:state",
            Event::PlayerQueue(_) => "player:queue",
            Event::PlayerQueueIndex(_) => "player:queue-index",
            Event::PlayerError(_) => "player:error",
            Event::PlayerStreamBrokeOff(_) => "player:stream-broke-off",
            Event::PlayerWaveform(_) => "player:waveform",
            Event::PlayerAnalysis(_) => "player:analysis",
            Event::AudioOutputFallback(_) => "audio:output-fallback",
            Event::AudioProfileApplied(_) => "audio:profile-applied",
            Event::HistoryChanged => "history:changed",
            Event::SessionEnded(_) => "session:ended",
            Event::DownloadState(_) => "download:state",
            Event::DownloadChanged(_) => "download:changed",
            Event::LibrarySync(_) => "library:sync",
            Event::LibraryChanged(_) => "library:changed",
            Event::SonicScan(_) => "sonic:scan",
        }
    }
}

/// What a user interface provides to the core. Called from the player thread
/// and from async tasks.
pub trait Host: Send + Sync + 'static {
    fn emit(&self, event: Event<'_>);

    /// The shared state, once the shell has built it.
    fn app_state(&self) -> Option<&crate::AppState>;

    /// The current track's cover in the disk cache, for OS surfaces that show
    /// one (the Windows taskbar preview).
    fn cover_changed(&self, _cover: Option<std::path::PathBuf>) {}
}

pub type HostRef = std::sync::Arc<dyn Host>;
