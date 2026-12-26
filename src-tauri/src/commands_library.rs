//! Tauri wrappers for `sonarune_core::commands_library`.

use sonarune_core::api::types::{
    AlbumDto, ArtistDto, CollectionDto, Page, PlaylistCleanup, PlaylistDto, TrackDto,
};
use sonarune_core::commands_library::*;
use sonarune_core::error::AppResult;
use sonarune_core::AppState;
use tauri::State;

#[tauri::command]
pub async fn get_collections(
    state: State<'_, AppState>,
    start_index: u32,
    limit: u32,
) -> AppResult<Page<CollectionDto>> {
    sonarune_core::commands_library::get_collections(&state, start_index, limit).await
}

#[tauri::command]
pub async fn get_collection(
    state: State<'_, AppState>,
    collection_id: String,
) -> AppResult<CollectionDetail> {
    sonarune_core::commands_library::get_collection(&state, collection_id).await
}

#[tauri::command]
pub async fn play_collection(
    state: State<'_, AppState>,
    collection_id: String,
    shuffle: bool,
) -> AppResult<()> {
    sonarune_core::commands_library::play_collection(&state, collection_id, shuffle).await
}

#[tauri::command]
pub async fn enqueue_collection(
    state: State<'_, AppState>,
    collection_id: String,
    next: bool,
    shuffle: bool,
) -> AppResult<()> {
    sonarune_core::commands_library::enqueue_collection(&state, collection_id, next, shuffle).await
}

#[tauri::command]
pub async fn get_playlists(state: State<'_, AppState>) -> AppResult<Vec<PlaylistDto>> {
    sonarune_core::commands_library::get_playlists(&state).await
}

#[tauri::command]
pub async fn get_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
) -> AppResult<PlaylistDetail> {
    sonarune_core::commands_library::get_playlist(&state, playlist_id).await
}

#[tauri::command]
pub async fn create_playlist(
    state: State<'_, AppState>,
    name: String,
    track_ids: Vec<String>,
) -> AppResult<String> {
    sonarune_core::commands_library::create_playlist(&state, name, track_ids).await
}

#[tauri::command]
pub async fn duplicate_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    name: String,
) -> AppResult<String> {
    sonarune_core::commands_library::duplicate_playlist(&state, playlist_id, name).await
}

#[tauri::command]
pub async fn delete_playlist(state: State<'_, AppState>, playlist_id: String) -> AppResult<()> {
    sonarune_core::commands_library::delete_playlist(&state, playlist_id).await
}

#[tauri::command]
pub async fn rename_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    name: String,
) -> AppResult<()> {
    sonarune_core::commands_library::rename_playlist(&state, playlist_id, name).await
}

#[tauri::command]
pub async fn playlist_add(
    state: State<'_, AppState>,
    playlist_id: String,
    track_ids: Vec<String>,
) -> AppResult<Option<usize>> {
    sonarune_core::commands_library::playlist_add(&state, playlist_id, track_ids).await
}

#[tauri::command]
pub async fn playlist_remove(
    state: State<'_, AppState>,
    playlist_id: String,
    entry_ids: Vec<String>,
) -> AppResult<()> {
    sonarune_core::commands_library::playlist_remove(&state, playlist_id, entry_ids).await
}

#[tauri::command]
pub async fn playlist_move(
    state: State<'_, AppState>,
    playlist_id: String,
    entry_id: String,
    new_index: usize,
) -> AppResult<()> {
    sonarune_core::commands_library::playlist_move(&state, playlist_id, entry_id, new_index).await
}

#[tauri::command]
pub async fn remove_playlist_duplicates(
    state: State<'_, AppState>,
    playlist_id: String,
) -> AppResult<PlaylistCleanup> {
    sonarune_core::commands_library::remove_playlist_duplicates(&state, playlist_id).await
}

#[tauri::command]
pub async fn transfer_playlist_entries(
    state: State<'_, AppState>,
    source_playlist_id: String,
    target_playlist_id: String,
    entry_ids: Vec<String>,
    move_entries: bool,
) -> AppResult<PlaylistTransfer> {
    sonarune_core::commands_library::transfer_playlist_entries(
        &state,
        source_playlist_id,
        target_playlist_id,
        entry_ids,
        move_entries,
    )
    .await
}

#[tauri::command]
pub async fn play_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    start_index: usize,
) -> AppResult<()> {
    sonarune_core::commands_library::play_playlist(&state, playlist_id, start_index).await
}

#[tauri::command]
pub async fn delete_items(state: State<'_, AppState>, item_ids: Vec<String>) -> AppResult<()> {
    sonarune_core::commands_library::delete_items(&state, item_ids).await
}

#[tauri::command]
pub async fn set_favorite(
    state: State<'_, AppState>,
    item_id: String,
    favorite: bool,
) -> AppResult<()> {
    sonarune_core::commands_library::set_favorite(&state, item_id, favorite).await
}

#[tauri::command]
pub async fn get_home(state: State<'_, AppState>) -> AppResult<HomeData> {
    sonarune_core::commands_library::get_home(&state).await
}

#[tauri::command]
pub async fn get_favorites(state: State<'_, AppState>) -> AppResult<FavoritesData> {
    sonarune_core::commands_library::get_favorites(&state).await
}

#[tauri::command]
pub async fn get_favorite_tracks(
    state: State<'_, AppState>,
    start_index: u32,
    limit: u32,
) -> AppResult<Page<TrackDto>> {
    sonarune_core::commands_library::get_favorite_tracks(&state, start_index, limit).await
}

#[tauri::command]
pub async fn get_favorite_albums(
    state: State<'_, AppState>,
    start_index: u32,
    limit: u32,
) -> AppResult<Page<AlbumDto>> {
    sonarune_core::commands_library::get_favorite_albums(&state, start_index, limit).await
}

#[tauri::command]
pub async fn get_favorite_artists(
    state: State<'_, AppState>,
    start_index: u32,
    limit: u32,
) -> AppResult<Page<ArtistDto>> {
    sonarune_core::commands_library::get_favorite_artists(&state, start_index, limit).await
}

#[tauri::command]
pub async fn get_stats(state: State<'_, AppState>) -> AppResult<StatsData> {
    sonarune_core::commands_library::get_stats(&state).await
}

#[tauri::command]
pub async fn history_page(
    state: State<'_, AppState>,
    before: Option<i64>,
    limit: u32,
) -> AppResult<Vec<crate::history::HistoryEntry>> {
    sonarune_core::commands_library::history_page(&state, before, limit).await
}

#[tauri::command]
pub async fn history_years(state: State<'_, AppState>) -> AppResult<crate::history::HistoryYears> {
    sonarune_core::commands_library::history_years(&state).await
}

#[tauri::command]
pub async fn history_year(
    state: State<'_, AppState>,
    year: i32,
) -> AppResult<crate::history::YearReview> {
    sonarune_core::commands_library::history_year(&state, year).await
}

#[tauri::command]
pub async fn history_delete(state: State<'_, AppState>, id: i64) -> AppResult<bool> {
    sonarune_core::commands_library::history_delete(&state, id).await
}

#[tauri::command]
pub async fn history_clear(state: State<'_, AppState>) -> AppResult<usize> {
    sonarune_core::commands_library::history_clear(&state).await
}

#[tauri::command]
pub async fn history_stranded(
    state: State<'_, AppState>,
) -> AppResult<Vec<crate::history::StrandedPlays>> {
    sonarune_core::commands_library::history_stranded(&state).await
}

#[tauri::command]
pub async fn history_claim_stranded(
    state: State<'_, AppState>,
    server_id: String,
) -> AppResult<usize> {
    sonarune_core::commands_library::history_claim_stranded(&state, server_id).await
}

#[tauri::command]
pub async fn history_forget_stranded(
    state: State<'_, AppState>,
    server_id: String,
) -> AppResult<usize> {
    sonarune_core::commands_library::history_forget_stranded(&state, server_id).await
}
