//! Tauri wrappers for `sonarune_core::commands_discover`.

use sonarune_core::api::types::{AlbumDto, ArtistDto, GenreDto, Page, SmartFilter, TrackDto};
use sonarune_core::commands_discover::*;
use sonarune_core::error::AppResult;
use sonarune_core::AppState;
use tauri::State;

#[tauri::command]
pub async fn get_genres(state: State<'_, AppState>) -> AppResult<Vec<GenreDto>> {
    sonarune_core::commands_discover::get_genres(&state).await
}

#[tauri::command]
pub async fn get_genres_by_id(
    state: State<'_, AppState>,
    genre_ids: Vec<String>,
) -> AppResult<Vec<GenreDto>> {
    sonarune_core::commands_discover::get_genres_by_id(&state, genre_ids).await
}

#[tauri::command]
pub async fn letter_index(
    state: State<'_, AppState>,
    kind: String,
    letter: String,
    genre_id: Option<String>,
) -> AppResult<i64> {
    sonarune_core::commands_discover::letter_index(&state, kind, letter, genre_id).await
}

#[tauri::command]
pub async fn get_similar_artists(
    state: State<'_, AppState>,
    artist_id: String,
    limit: u32,
) -> AppResult<Vec<ArtistDto>> {
    sonarune_core::commands_discover::get_similar_artists(&state, artist_id, limit).await
}

#[tauri::command]
pub async fn get_discover(state: State<'_, AppState>) -> AppResult<DiscoverData> {
    sonarune_core::commands_discover::get_discover(&state).await
}

#[tauri::command]
pub async fn get_discover_random_albums(
    state: State<'_, AppState>,
    start_index: u32,
    limit: u32,
) -> AppResult<Page<AlbumDto>> {
    sonarune_core::commands_discover::get_discover_random_albums(&state, start_index, limit).await
}

#[tauri::command]
pub async fn get_discover_mix_seeds(
    state: State<'_, AppState>,
    start_index: u32,
    limit: u32,
) -> AppResult<Page<TrackDto>> {
    sonarune_core::commands_discover::get_discover_mix_seeds(&state, start_index, limit).await
}

#[tauri::command]
pub async fn get_discover_similar_artists(
    state: State<'_, AppState>,
    artist_id: Option<String>,
    limit: u32,
) -> AppResult<SimilarArtistsRow> {
    sonarune_core::commands_discover::get_discover_similar_artists(&state, artist_id, limit).await
}

#[tauri::command]
pub async fn get_discover_decades(state: State<'_, AppState>) -> AppResult<Vec<DecadeDto>> {
    sonarune_core::commands_discover::get_discover_decades(&state).await
}

#[tauri::command]
pub async fn get_discover_decade_albums(
    state: State<'_, AppState>,
    start_year: i32,
    start_index: u32,
    limit: u32,
) -> AppResult<Page<AlbumDto>> {
    sonarune_core::commands_discover::get_discover_decade_albums(
        &state,
        start_year,
        start_index,
        limit,
    )
    .await
}

#[tauri::command]
pub async fn get_long_not_heard_albums(
    state: State<'_, AppState>,
    start_index: u32,
    limit: u32,
    reuse_recent: Option<bool>,
) -> AppResult<Page<AlbumDto>> {
    sonarune_core::commands_discover::get_long_not_heard_albums(
        &state,
        start_index,
        limit,
        reuse_recent,
    )
    .await
}

#[tauri::command]
pub async fn play_discover_albums(
    state: State<'_, AppState>,
    album_ids: Vec<String>,
    shuffle: bool,
) -> AppResult<()> {
    sonarune_core::commands_discover::play_discover_albums(&state, album_ids, shuffle).await
}

#[tauri::command]
pub async fn play_discover_tracks(
    state: State<'_, AppState>,
    track_ids: Vec<String>,
    shuffle: bool,
) -> AppResult<()> {
    sonarune_core::commands_discover::play_discover_tracks(&state, track_ids, shuffle).await
}

#[tauri::command]
pub async fn play_discover_genre(
    state: State<'_, AppState>,
    genre_id: String,
    shuffle: bool,
) -> AppResult<()> {
    sonarune_core::commands_discover::play_discover_genre(&state, genre_id, shuffle).await
}

#[tauri::command]
pub async fn play_discover_decade(
    state: State<'_, AppState>,
    start_year: i32,
    shuffle: bool,
) -> AppResult<()> {
    sonarune_core::commands_discover::play_discover_decade(&state, start_year, shuffle).await
}

#[tauri::command]
pub async fn query_smart_view(
    state: State<'_, AppState>,
    filter: SmartFilter,
    start_index: u32,
    limit: u32,
) -> AppResult<Page<TrackDto>> {
    sonarune_core::commands_discover::query_smart_view(&state, filter, start_index, limit).await
}

#[tauri::command]
pub async fn play_smart_view(
    state: State<'_, AppState>,
    filter: SmartFilter,
    shuffle: bool,
) -> AppResult<()> {
    sonarune_core::commands_discover::play_smart_view(&state, filter, shuffle).await
}

#[tauri::command]
pub async fn materialize_smart_view(
    state: State<'_, AppState>,
    name: String,
    filter: SmartFilter,
) -> AppResult<String> {
    sonarune_core::commands_discover::materialize_smart_view(&state, name, filter).await
}
