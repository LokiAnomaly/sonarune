//! Tauri wrappers for `sonarune_core::commands_metadata`.

use sonarune_core::api::types::{
    BulkMetadataEdits, BulkMetadataResult, EditableMetadata, MetadataEdits,
};
use sonarune_core::error::AppResult;
use sonarune_core::AppState;
use tauri::State;

#[tauri::command]
pub async fn get_item_metadata(
    state: State<'_, AppState>,
    item_id: String,
) -> AppResult<EditableMetadata> {
    sonarune_core::commands_metadata::get_item_metadata(&state, item_id).await
}

#[tauri::command]
pub async fn update_items_metadata(
    state: State<'_, AppState>,
    item_ids: Vec<String>,
    edits: BulkMetadataEdits,
) -> AppResult<BulkMetadataResult> {
    sonarune_core::commands_metadata::update_items_metadata(&state, item_ids, edits).await
}

#[tauri::command]
pub async fn update_item_metadata(
    state: State<'_, AppState>,
    item_id: String,
    edits: MetadataEdits,
) -> AppResult<()> {
    sonarune_core::commands_metadata::update_item_metadata(&state, item_id, edits).await
}
