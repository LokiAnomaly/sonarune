use sonarune_core::db_recovery::DatabaseRecovery;

/// Where a damaged database was set aside at this start; `None` normally.
#[tauri::command]
pub fn get_database_recovery(recovery: tauri::State<'_, DatabaseRecovery>) -> Option<String> {
    recovery.set_aside_path()
}
