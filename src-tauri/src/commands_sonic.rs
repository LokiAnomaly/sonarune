//! Tauri wrappers for `sonarune_core::commands_sonic`.

use sonarune_core::error::AppResult;
use sonarune_core::sonic_scan::ScanStatus;
use sonarune_core::AppState;
use tauri::State;

#[tauri::command]
pub async fn sonic_status(state: State<'_, AppState>) -> AppResult<ScanStatus> {
    sonarune_core::commands_sonic::sonic_status(&state).await
}

#[tauri::command]
pub async fn sonic_set_scan(state: State<'_, AppState>, enabled: bool) -> AppResult<()> {
    sonarune_core::commands_sonic::sonic_set_scan(&state, enabled).await
}

#[tauri::command]
pub async fn sonic_radio(state: State<'_, AppState>, item_id: String) -> AppResult<()> {
    sonarune_core::commands_sonic::sonic_radio(&state, item_id).await
}

#[tauri::command]
pub async fn sonic_path(
    state: State<'_, AppState>,
    from_id: String,
    to_id: String,
    steps: u32,
) -> AppResult<()> {
    sonarune_core::commands_sonic::sonic_path(&state, from_id, to_id, steps).await
}
