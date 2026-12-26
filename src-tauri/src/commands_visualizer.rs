//! Tauri wrappers for `sonarune_core::commands_visualizer`.

use sonarune_core::error::AppResult;

#[tauri::command]
pub async fn fetch_weekly_preset(file: String) -> AppResult<String> {
    sonarune_core::commands_visualizer::fetch_weekly_preset(file).await
}
