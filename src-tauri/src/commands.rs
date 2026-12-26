//! Tauri wrappers for `sonarune_core::commands`.

use sonarune_core::api::types::{AlbumDto, ArtistDto, LyricsDto, Page, TrackDto, TrackInfoDto};
use sonarune_core::cache::{CacheInfo, CoverCache};
use sonarune_core::commands::*;
use sonarune_core::desktop::DesktopSettings;
use sonarune_core::error::{AppError, AppResult};
use sonarune_core::lyrics_online::{LyricsQuery, LyricsSettings};
use sonarune_core::pcm::PcmSink;
use sonarune_core::player::{self, PlayerState};
use sonarune_core::AppState;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{Manager, State};

#[tauri::command]
pub async fn restore_session(state: State<'_, AppState>) -> AppResult<Option<SessionInfo>> {
    sonarune_core::commands::restore_session(&state).await
}

#[tauri::command]
pub async fn connect(
    state: State<'_, AppState>,
    downloads: State<'_, crate::download::DownloadManager>,
    server_url: String,
    username: String,
    password: String,
    accept_invalid_certs: bool,
    trust_fingerprint: Option<String>,
) -> AppResult<ConnectResult> {
    sonarune_core::commands::connect(
        &state,
        &downloads,
        server_url,
        username,
        password,
        accept_invalid_certs,
        trust_fingerprint,
    )
    .await
}

#[tauri::command]
pub async fn quick_connect_start(
    state: State<'_, AppState>,
    server_url: String,
    accept_invalid_certs: bool,
) -> AppResult<QuickConnectSession> {
    sonarune_core::commands::quick_connect_start(&state, server_url, accept_invalid_certs).await
}

#[tauri::command]
pub async fn quick_connect_poll(
    state: State<'_, AppState>,
    downloads: State<'_, crate::download::DownloadManager>,
    server_url: String,
    accept_invalid_certs: bool,
    secret: String,
) -> AppResult<Option<SessionInfo>> {
    sonarune_core::commands::quick_connect_poll(
        &state,
        &downloads,
        server_url,
        accept_invalid_certs,
        secret,
    )
    .await
}

#[tauri::command]
pub async fn disconnect(
    state: State<'_, AppState>,
    downloads: State<'_, crate::download::DownloadManager>,
) -> AppResult<()> {
    sonarune_core::commands::disconnect(&state, &downloads).await
}

#[tauri::command]
pub async fn list_trusted_certificates(
    state: State<'_, AppState>,
) -> AppResult<Vec<crate::store::TrustedCert>> {
    sonarune_core::commands::list_trusted_certificates(&state).await
}

#[tauri::command]
pub async fn forget_trusted_certificate(
    state: State<'_, AppState>,
    server_url: String,
    fingerprint: String,
) -> AppResult<()> {
    sonarune_core::commands::forget_trusted_certificate(&state, server_url, fingerprint).await
}

#[tauri::command]
pub async fn trust_session_certificate(
    state: State<'_, AppState>,
    fingerprint: String,
) -> AppResult<()> {
    sonarune_core::commands::trust_session_certificate(&state, fingerprint).await
}

#[tauri::command]
pub async fn get_albums(
    state: State<'_, AppState>,
    start_index: u32,
    limit: u32,
    genre_id: Option<String>,
    sort: Option<String>,
    favorites_only: Option<bool>,
    played: Option<String>,
) -> AppResult<Page<AlbumDto>> {
    sonarune_core::commands::get_albums(
        &state,
        start_index,
        limit,
        genre_id,
        sort,
        favorites_only,
        played,
    )
    .await
}

#[tauri::command]
pub async fn get_album(state: State<'_, AppState>, album_id: String) -> AppResult<AlbumDetail> {
    sonarune_core::commands::get_album(&state, album_id).await
}

#[tauri::command]
pub async fn get_artists(
    state: State<'_, AppState>,
    start_index: u32,
    limit: u32,
) -> AppResult<Page<ArtistDto>> {
    sonarune_core::commands::get_artists(&state, start_index, limit).await
}

#[tauri::command]
pub async fn get_artist(state: State<'_, AppState>, artist_id: String) -> AppResult<ArtistDetail> {
    sonarune_core::commands::get_artist(&state, artist_id).await
}

#[tauri::command]
pub async fn get_track_info(
    state: State<'_, AppState>,
    item_id: String,
) -> AppResult<TrackInfoDto> {
    sonarune_core::commands::get_track_info(&state, item_id).await
}

#[tauri::command]
pub async fn queue_downloads(
    downloads: State<'_, crate::download::DownloadManager>,
    requests: Vec<crate::download::DownloadRequest>,
) -> AppResult<Vec<crate::download::DownloadTask>> {
    sonarune_core::commands::queue_downloads(&downloads, requests).await
}

#[tauri::command]
pub async fn get_downloads(
    downloads: State<'_, crate::download::DownloadManager>,
) -> AppResult<crate::download::DownloadSnapshot> {
    sonarune_core::commands::get_downloads(&downloads).await
}

#[tauri::command]
pub async fn cancel_download(
    downloads: State<'_, crate::download::DownloadManager>,
    id: String,
) -> AppResult<()> {
    sonarune_core::commands::cancel_download(&downloads, id).await
}

#[tauri::command]
pub async fn retry_download(
    downloads: State<'_, crate::download::DownloadManager>,
    id: String,
) -> AppResult<()> {
    sonarune_core::commands::retry_download(&downloads, id).await
}

#[tauri::command]
pub async fn retry_failed_downloads(
    downloads: State<'_, crate::download::DownloadManager>,
) -> AppResult<usize> {
    sonarune_core::commands::retry_failed_downloads(&downloads).await
}

#[tauri::command]
pub async fn cancel_all_downloads(
    downloads: State<'_, crate::download::DownloadManager>,
) -> AppResult<()> {
    sonarune_core::commands::cancel_all_downloads(&downloads).await
}

#[tauri::command]
pub async fn clear_finished_downloads(
    downloads: State<'_, crate::download::DownloadManager>,
) -> AppResult<()> {
    sonarune_core::commands::clear_finished_downloads(&downloads).await
}

#[tauri::command]
pub async fn open_downloads_folder(
    downloads: State<'_, crate::download::DownloadManager>,
) -> AppResult<()> {
    sonarune_core::commands::open_downloads_folder(&downloads).await
}

#[tauri::command]
pub async fn get_songs(
    state: State<'_, AppState>,
    start_index: u32,
    limit: u32,
) -> AppResult<Page<TrackDto>> {
    sonarune_core::commands::get_songs(&state, start_index, limit).await
}

#[tauri::command]
pub async fn get_tracks(
    state: State<'_, AppState>,
    track_ids: Vec<String>,
) -> AppResult<Vec<TrackDto>> {
    sonarune_core::commands::get_tracks(&state, track_ids).await
}

#[tauri::command]
pub async fn play_album(
    state: State<'_, AppState>,
    album_id: String,
    start_index: usize,
) -> AppResult<()> {
    sonarune_core::commands::play_album(&state, album_id, start_index).await
}

#[tauri::command]
pub async fn play_track_in_album(
    state: State<'_, AppState>,
    track_id: String,
    album_id: Option<String>,
) -> AppResult<()> {
    sonarune_core::commands::play_track_in_album(&state, track_id, album_id).await
}

#[tauri::command]
pub async fn enqueue_album(
    state: State<'_, AppState>,
    album_id: String,
    next: bool,
) -> AppResult<()> {
    sonarune_core::commands::enqueue_album(&state, album_id, next).await
}

#[tauri::command]
pub async fn enqueue_tracks(
    state: State<'_, AppState>,
    track_ids: Vec<String>,
    next: bool,
) -> AppResult<()> {
    sonarune_core::commands::enqueue_tracks(&state, track_ids, next).await
}

#[tauri::command]
pub async fn search(state: State<'_, AppState>, term: String) -> AppResult<SearchResults> {
    sonarune_core::commands::search(&state, term).await
}

#[tauri::command]
pub async fn search_page(
    state: State<'_, AppState>,
    term: String,
    kind: String,
    start_index: u32,
    limit: u32,
) -> AppResult<SearchPage> {
    sonarune_core::commands::search_page(&state, term, kind, start_index, limit).await
}

#[tauri::command]
pub fn player_toggle(state: State<'_, AppState>) -> AppResult<()> {
    sonarune_core::commands::player_toggle(&state)
}

#[tauri::command]
pub fn player_next(state: State<'_, AppState>) -> AppResult<()> {
    sonarune_core::commands::player_next(&state)
}

#[tauri::command]
pub fn player_prev(state: State<'_, AppState>) -> AppResult<()> {
    sonarune_core::commands::player_prev(&state)
}

#[tauri::command]
pub fn player_seek(state: State<'_, AppState>, position_ms: u64) -> AppResult<()> {
    sonarune_core::commands::player_seek(&state, position_ms)
}

#[tauri::command]
pub fn player_set_volume(state: State<'_, AppState>, volume: f32) -> AppResult<()> {
    sonarune_core::commands::player_set_volume(&state, volume)
}

#[tauri::command]
pub fn player_set_shuffle_mode(
    state: State<'_, AppState>,
    shuffle_mode: player::ShuffleMode,
) -> AppResult<()> {
    sonarune_core::commands::player_set_shuffle_mode(&state, shuffle_mode)
}

#[tauri::command]
pub fn player_set_repeat(state: State<'_, AppState>, repeat: player::RepeatMode) -> AppResult<()> {
    sonarune_core::commands::player_set_repeat(&state, repeat)
}

#[tauri::command]
pub fn queue_clear(state: State<'_, AppState>) -> AppResult<()> {
    sonarune_core::commands::queue_clear(&state)
}

#[tauri::command]
pub fn queue_remove_played(state: State<'_, AppState>) -> AppResult<()> {
    sonarune_core::commands::queue_remove_played(&state)
}

#[tauri::command]
pub fn queue_remove_duplicates(state: State<'_, AppState>) -> AppResult<()> {
    sonarune_core::commands::queue_remove_duplicates(&state)
}

#[tauri::command]
pub fn queue_undo(state: State<'_, AppState>) -> AppResult<()> {
    sonarune_core::commands::queue_undo(&state)
}

#[tauri::command]
pub async fn get_player_state(state: State<'_, AppState>) -> AppResult<PlayerState> {
    sonarune_core::commands::get_player_state(&state).await
}

#[tauri::command]
pub async fn get_waveform(
    state: State<'_, AppState>,
    item_id: String,
) -> AppResult<Option<Vec<u8>>> {
    sonarune_core::commands::get_waveform(&state, item_id).await
}

#[tauri::command]
pub async fn get_track_analysis(
    state: State<'_, AppState>,
    item_id: String,
) -> AppResult<Option<player::TrackAnalysisInfo>> {
    sonarune_core::commands::get_track_analysis(&state, item_id).await
}

#[tauri::command]
pub async fn get_queue(state: State<'_, AppState>) -> AppResult<player::QueueSnapshot> {
    sonarune_core::commands::get_queue(&state).await
}

#[tauri::command]
pub fn visualizer_unsubscribe(state: State<'_, AppState>, channel_id: u32) {
    sonarune_core::commands::visualizer_unsubscribe(&state, channel_id)
}

#[tauri::command]
pub async fn play_instant_mix(state: State<'_, AppState>, item_id: String) -> AppResult<()> {
    sonarune_core::commands::play_instant_mix(&state, item_id).await
}

#[tauri::command]
pub fn player_set_speed(
    state: State<'_, AppState>,
    speed: f32,
    preserve_pitch: bool,
) -> AppResult<()> {
    sonarune_core::commands::player_set_speed(&state, speed, preserve_pitch)
}

#[tauri::command]
pub fn set_sleep_timer(
    state: State<'_, AppState>,
    minutes: Option<u32>,
    end_of_track: bool,
    fade_seconds: u32,
) -> AppResult<()> {
    sonarune_core::commands::set_sleep_timer(&state, minutes, end_of_track, fade_seconds)
}

#[tauri::command]
pub fn player_set_stop_after(
    state: State<'_, AppState>,
    mode: crate::player::StopAfter,
    item_id: Option<String>,
    entry_id: Option<String>,
) -> AppResult<()> {
    sonarune_core::commands::player_set_stop_after(&state, mode, item_id, entry_id)
}

#[tauri::command]
pub async fn get_extras_settings(state: State<'_, AppState>) -> AppResult<player::ExtrasSettings> {
    sonarune_core::commands::get_extras_settings(&state).await
}

#[tauri::command]
pub async fn set_extras_settings(
    state: State<'_, AppState>,
    settings: player::ExtrasSettings,
) -> AppResult<()> {
    sonarune_core::commands::set_extras_settings(&state, settings).await
}

#[tauri::command]
pub async fn export_settings(state: State<'_, AppState>) -> AppResult<String> {
    sonarune_core::commands::export_settings(&state).await
}

#[tauri::command]
pub async fn import_settings(
    state: State<'_, AppState>,
    cache: State<'_, CoverCache>,
    json: String,
) -> AppResult<Vec<String>> {
    sonarune_core::commands::import_settings(&state, &cache, json).await
}

#[tauri::command]
pub async fn get_playback_settings(
    state: State<'_, AppState>,
) -> AppResult<player::PlaybackSettings> {
    sonarune_core::commands::get_playback_settings(&state).await
}

#[tauri::command]
pub async fn set_playback_settings(
    state: State<'_, AppState>,
    settings: player::PlaybackSettings,
) -> AppResult<player::PlaybackSettings> {
    sonarune_core::commands::set_playback_settings(&state, settings).await
}

#[tauri::command]
pub async fn list_audio_devices() -> crate::audio_devices::AudioDeviceSnapshot {
    sonarune_core::commands::list_audio_devices().await
}

#[tauri::command]
pub async fn restore_output_device(
    state: State<'_, AppState>,
) -> AppResult<crate::audio_devices::AudioDeviceSnapshot> {
    sonarune_core::commands::restore_output_device(&state).await
}

#[tauri::command]
pub async fn get_desktop_settings(state: State<'_, AppState>) -> AppResult<DesktopSettings> {
    sonarune_core::commands::get_desktop_settings(&state).await
}

#[tauri::command]
pub async fn set_desktop_settings(
    state: State<'_, AppState>,
    cache: State<'_, CoverCache>,
    settings: DesktopSettings,
) -> AppResult<DesktopSettings> {
    sonarune_core::commands::set_desktop_settings(&state, &cache, settings).await
}

#[tauri::command]
pub async fn get_cache_info(cache: State<'_, CoverCache>) -> AppResult<CacheInfo> {
    sonarune_core::commands::get_cache_info(&cache).await
}

#[tauri::command]
pub async fn clear_cover_cache(cache: State<'_, CoverCache>) -> AppResult<CacheInfo> {
    sonarune_core::commands::clear_cover_cache(&cache).await
}

#[tauri::command]
pub async fn get_audio_settings(state: State<'_, AppState>) -> AppResult<player::DspParams> {
    sonarune_core::commands::get_audio_settings(&state).await
}

#[tauri::command]
pub async fn set_audio_settings(
    state: State<'_, AppState>,
    params: player::DspParams,
) -> AppResult<()> {
    sonarune_core::commands::set_audio_settings(&state, params).await
}

#[tauri::command]
pub async fn get_audio_profiles(
    state: State<'_, AppState>,
) -> AppResult<crate::audio_profiles::AudioProfilesInfo> {
    sonarune_core::commands::get_audio_profiles(&state).await
}

#[tauri::command]
pub async fn set_audio_profiles_enabled(
    state: State<'_, AppState>,
    enabled: bool,
) -> AppResult<crate::audio_profiles::AudioProfilesInfo> {
    sonarune_core::commands::set_audio_profiles_enabled(&state, enabled).await
}

#[tauri::command]
pub async fn delete_audio_profile(
    state: State<'_, AppState>,
    device: String,
) -> AppResult<crate::audio_profiles::AudioProfilesInfo> {
    sonarune_core::commands::delete_audio_profile(&state, device).await
}

#[tauri::command]
pub async fn check_library_now(state: State<'_, AppState>) -> AppResult<u64> {
    sonarune_core::commands::check_library_now(&state).await
}

#[tauri::command]
pub async fn check_server(state: State<'_, AppState>) -> AppResult<ServerCheck> {
    sonarune_core::commands::check_server(&state).await
}

#[tauri::command]
pub async fn get_lyrics(
    state: State<'_, AppState>,
    item_id: String,
    track: Option<LyricsQuery>,
) -> AppResult<LyricsDto> {
    sonarune_core::commands::get_lyrics(&state, item_id, track).await
}

#[tauri::command]
pub async fn get_lyrics_settings(state: State<'_, AppState>) -> AppResult<LyricsSettings> {
    sonarune_core::commands::get_lyrics_settings(&state).await
}

#[tauri::command]
pub async fn set_lyrics_settings(
    state: State<'_, AppState>,
    settings: LyricsSettings,
) -> AppResult<()> {
    sonarune_core::commands::set_lyrics_settings(&state, settings).await
}

#[tauri::command]
pub fn queue_remove(
    state: State<'_, AppState>,
    index: usize,
    item_id: String,
    entry_id: Option<String>,
) -> AppResult<()> {
    sonarune_core::commands::queue_remove(&state, index, item_id, entry_id)
}

#[tauri::command]
pub fn queue_jump(state: State<'_, AppState>, index: usize) -> AppResult<()> {
    sonarune_core::commands::queue_jump(&state, index)
}

#[tauri::command]
pub fn queue_move(state: State<'_, AppState>, from: usize, to: usize) -> AppResult<()> {
    sonarune_core::commands::queue_move(&state, from, to)
}

/// Hands the audio tap's frames to a webview's IPC channel.
struct ChannelSink(Channel<InvokeResponseBody>);

impl PcmSink for ChannelSink {
    fn id(&self) -> u32 {
        self.0.id()
    }

    fn send(&self, frame: Vec<u8>) -> bool {
        self.0.send(InvokeResponseBody::Raw(frame)).is_ok()
    }
}

#[tauri::command]
pub fn visualizer_subscribe(
    state: State<'_, AppState>,
    window: tauri::Window,
    channel: Channel<InvokeResponseBody>,
    consumer: Option<player::tap::TapConsumer>,
) {
    sonarune_core::commands::visualizer_subscribe(
        &state,
        window.label().to_string(),
        consumer,
        Box::new(ChannelSink(channel)),
    );
}

#[tauri::command]
pub async fn save_settings_export(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> AppResult<String> {
    sonarune_core::commands::save_settings_export(downloads_folder(&app)?, &state).await
}

/// Where downloads and exports go: the system's downloads folder, or a
/// `downloads` folder in the app's data where the system names none -- a Linux
/// desktop without `~/.config/user-dirs.dirs`, where the diagnostic export
/// failed with "no downloads folder" and "show in folder" with it. One place,
/// so the files land where `reveal_path` lets the file manager look.
pub(crate) fn downloads_folder(app: &tauri::AppHandle) -> AppResult<std::path::PathBuf> {
    if let Ok(dir) = app.path().download_dir() {
        return Ok(dir);
    }
    app.path()
        .app_data_dir()
        .map(|data| data.join("downloads"))
        .map_err(|e| AppError::Other(format!("no downloads folder: {e}")))
}

#[tauri::command]
pub fn set_tray_labels(app: tauri::AppHandle, labels: crate::tray::TrayLabels) {
    crate::tray::set_labels(&app, labels);
}

#[tauri::command]
pub async fn export_diagnostics(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    cache: State<'_, CoverCache>,
) -> AppResult<String> {
    let dir = downloads_folder(&app)?;
    sonarune_core::commands::export_diagnostics(dir, tauri::VERSION, &state, &cache).await
}

#[tauri::command]
pub async fn reveal_path(app: tauri::AppHandle, path: String) -> AppResult<()> {
    sonarune_core::commands::reveal_path(downloads_folder(&app)?, path).await
}
