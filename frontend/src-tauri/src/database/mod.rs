pub mod commands;
pub mod manager;
pub mod models;
pub mod repositories;
pub mod setup;

/// In the background: the vault may be slow, or wait for the user to answer the system.
/// Until a key moves, it keeps being read from the database.
pub(crate) fn move_saved_keys(pool: sqlx::SqlitePool) {
    let Some(vault) = crate::secrets::vault() else { return };
    tauri::async_runtime::spawn(async move {
        match repositories::setting::move_keys_to_vault(&pool, vault).await {
            Ok(0) => {}
            Ok(moved) => log::info!("{moved} saved key(s) moved to the system vault"),
            Err(error) => log::warn!("Saved keys were not moved to the system vault: {error}"),
        }
    });
}
