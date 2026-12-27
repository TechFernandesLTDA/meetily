use crate::database::models::{Setting, TranscriptSetting};
use crate::secrets::Vault;
use crate::summary::CustomOpenAIConfig;
use sqlx::SqlitePool;

#[derive(serde::Deserialize, Debug)]
pub struct SaveModelConfigRequest {
    pub provider: String,
    pub model: String,
    #[serde(rename = "whisperModel")]
    pub whisper_model: String,
    #[serde(rename = "apiKey")]
    pub api_key: Option<String>,
    #[serde(rename = "ollamaEndpoint")]
    pub ollama_endpoint: Option<String>,
}

#[derive(serde::Deserialize, Debug)]
pub struct SaveTranscriptConfigRequest {
    pub provider: String,
    pub model: String,
    #[serde(rename = "apiKey")]
    pub api_key: Option<String>,
}

pub struct SettingsRepository;

const CUSTOM_OPENAI_SECRET: &str = "summary/custom-openai";

/// The move at start must not put an old key over one the user saves at the same moment.
static KEYS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Column of `settings` that keeps the key when the vault is not available.
fn summary_key_column(provider: &str) -> std::result::Result<Option<&'static str>, sqlx::Error> {
    Ok(Some(match provider {
        "openai" => "openaiApiKey",
        "claude" => "anthropicApiKey",
        "ollama" => "ollamaApiKey",
        "groq" => "groqApiKey",
        "openrouter" => "openRouterApiKey",
        "meetily-plus" => "meetilyPlusApiKey",
        "builtin-ai" => return Ok(None), // No API key needed
        _ => return Err(sqlx::Error::Protocol(format!("Invalid provider: {}", provider).into())),
    }))
}

/// Same, for `transcript_settings`.
fn transcript_key_column(provider: &str) -> std::result::Result<Option<&'static str>, sqlx::Error> {
    Ok(Some(match provider {
        "localWhisper" => "whisperApiKey",
        "deepgram" => "deepgramApiKey",
        "elevenLabs" => "elevenLabsApiKey",
        "groq" => "groqApiKey",
        "openai" => "openaiApiKey",
        "parakeet" => return Ok(None), // Parakeet doesn't need an API key
        _ => return Err(sqlx::Error::Protocol(format!("Invalid provider: {}", provider).into())),
    }))
}

fn secret_name(kind: &str, provider: &str) -> String {
    format!("{kind}/{provider}")
}

/// True when the vault now holds the value, and the database must not keep a copy.
async fn store_secret(vault: Option<&Vault>, name: &str, value: &str) -> bool {
    let Some(vault) = vault else { return false };
    match vault.set(name, value).await {
        Ok(()) => true,
        Err(error) => {
            log::warn!("Key '{name}' stays in the database: {error}");
            false
        }
    }
}

/// The vault did not answer when the key of the user's server was read, so the screen shows an
/// empty field. Saving that screen must not erase a key the user never saw.
static CUSTOM_KEY_UNREAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

async fn load_secret(vault: Option<&Vault>, name: &str) -> Option<String> {
    read_secret(vault, name).await.unwrap_or_default()
}

/// `Err` when there is a vault and it did not answer: the key may exist.
async fn read_secret(vault: Option<&Vault>, name: &str) -> Result<Option<String>, crate::secrets::VaultError> {
    let Some(vault) = vault else { return Ok(None) };
    vault.get(name).await.inspect_err(|error| log::warn!("Key '{name}' could not be read: {error}"))
}

/// Fails only when the vault answers and still keeps the key. A computer without a vault
/// has nothing to forget there.
async fn forget_secret(vault: Option<&Vault>, name: &str) -> std::result::Result<(), sqlx::Error> {
    let Some(vault) = vault else { return Ok(()) };
    let Err(error) = vault.delete(name).await else { return Ok(()) };
    if vault.get(name).await.is_ok() {
        return Err(sqlx::Error::Protocol(error.to_string()));
    }
    log::warn!("Key '{name}' was not looked for in the vault: {error}");
    Ok(())
}

/// Moves the keys saved by earlier versions from the database to the vault. Each one leaves
/// the database only after it was read back from the vault, so a failure changes nothing
/// and the next start tries again. Returns how many moved.
pub async fn move_keys_to_vault(pool: &SqlitePool, vault: &Vault) -> std::result::Result<usize, sqlx::Error> {
    let summary = ["openai", "claude", "ollama", "groq", "openrouter", "meetily-plus"];
    let transcript = ["localWhisper", "deepgram", "elevenLabs", "groq", "openai"];
    let mut columns = Vec::new();
    for provider in summary {
        columns.push(("settings", summary_key_column(provider)?, secret_name("summary", provider)));
    }
    for provider in transcript {
        columns.push(("transcript_settings", transcript_key_column(provider)?, secret_name("transcript", provider)));
    }

    let _guard = KEYS.lock().await;
    // Without this SQLite leaves the old value in the free space of the file.
    let mut connection = pool.acquire().await?;
    sqlx::query("PRAGMA secure_delete = ON").execute(&mut *connection).await?;

    let mut moved = 0;
    for (table, column, name) in columns {
        let Some(column) = column else { continue };
        let value: Option<String> = sqlx::query_scalar(&format!("SELECT \"{column}\" FROM {table} WHERE id = '1' LIMIT 1"))
            .fetch_optional(&mut *connection)
            .await?
            .flatten();
        let Some(value) = value.filter(|value| !value.trim().is_empty()) else { continue };
        if store_secret(Some(vault), &name, &value).await {
            sqlx::query(&format!("UPDATE {table} SET \"{column}\" = NULL WHERE id = '1'"))
                .execute(&mut *connection)
                .await?;
            moved += 1;
        }
    }

    let json: Option<String> = sqlx::query_scalar("SELECT customOpenAIConfig FROM settings WHERE id = '1' LIMIT 1")
        .fetch_optional(&mut *connection)
        .await?
        .flatten();
    if let Some(mut config) = json.and_then(|json| serde_json::from_str::<CustomOpenAIConfig>(&json).ok()) {
        if let Some(key) = config.api_key.take().filter(|key| !key.trim().is_empty()) {
            if store_secret(Some(vault), CUSTOM_OPENAI_SECRET, &key).await {
                let json = serde_json::to_string(&config).map_err(|e| sqlx::Error::Protocol(e.to_string()))?;
                sqlx::query("UPDATE settings SET customOpenAIConfig = ? WHERE id = '1'")
                    .bind(json)
                    .execute(&mut *connection)
                    .await?;
                moved += 1;
            }
        }
    }

    if moved > 0 {
        // The write-ahead log still has the old pages until it is folded into the file.
        sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)").execute(&mut *connection).await?;
    }
    Ok(moved)
}

// Transcript providers: localWhisper, deepgram, elevenLabs, groq, openai
// Summary providers: openai, claude, ollama, groq, added openrouter
// NOTE: Handle data exclusion in the higher layer as this is database abstraction layer(using SELECT *)

impl SettingsRepository {
    pub async fn get_model_config(
        pool: &SqlitePool,
    ) -> std::result::Result<Option<Setting>, sqlx::Error> {
        let setting = sqlx::query_as::<_, Setting>("SELECT * FROM settings LIMIT 1")
            .fetch_optional(pool)
            .await?;
        Ok(setting)
    }

    pub async fn save_model_config(
        pool: &SqlitePool,
        provider: &str,
        model: &str,
        whisper_model: &str,
        ollama_endpoint: Option<&str>,
    ) -> std::result::Result<(), sqlx::Error> {
        // Using id '1' for backward compatibility
        sqlx::query(
            r#"
            INSERT INTO settings (id, provider, model, whisperModel, ollamaEndpoint)
            VALUES ('1', $1, $2, $3, $4)
            ON CONFLICT(id) DO UPDATE SET
                provider = excluded.provider,
                model = excluded.model,
                whisperModel = excluded.whisperModel,
                ollamaEndpoint = excluded.ollamaEndpoint
            "#,
        )
        .bind(provider)
        .bind(model)
        .bind(whisper_model)
        .bind(ollama_endpoint)
        .execute(pool)
        .await?;

        Ok(())
    }

    pub async fn save_api_key(
        pool: &SqlitePool,
        provider: &str,
        api_key: &str,
    ) -> std::result::Result<(), sqlx::Error> {
        // Custom OpenAI uses JSON config (customOpenAIConfig) instead of a separate API key column
        if provider == "custom-openai" {
            return Err(sqlx::Error::Protocol(
                "custom-openai provider should use save_custom_openai_config() instead of save_api_key()".into(),
            ));
        }

        Self::save_api_key_in(pool, crate::secrets::vault(), provider, api_key).await
    }

    async fn save_api_key_in(
        pool: &SqlitePool,
        vault: Option<&Vault>,
        provider: &str,
        api_key: &str,
    ) -> std::result::Result<(), sqlx::Error> {
        let Some(api_key_column) = summary_key_column(provider)? else {
            return Ok(());
        };
        let _guard = KEYS.lock().await;
        let in_vault = store_secret(vault, &secret_name("summary", provider), api_key).await;
        let query = format!(
            r#"
            INSERT INTO settings (id, provider, model, whisperModel, "{}")
            VALUES ('1', 'openai', 'gpt-4o-2024-11-20', 'large-v3', $1)
            ON CONFLICT(id) DO UPDATE SET
                "{}" = $1
            "#,
            api_key_column, api_key_column
        );
        sqlx::query(&query).bind((!in_vault).then_some(api_key)).execute(pool).await?;

        Ok(())
    }

    pub async fn get_api_key(
        pool: &SqlitePool,
        provider: &str,
    ) -> std::result::Result<Option<String>, sqlx::Error> {
        // Custom OpenAI uses JSON config - extract API key from there
        if provider == "custom-openai" {
            let config = Self::get_custom_openai_config(pool).await?;
            return Ok(config.and_then(|c| c.api_key));
        }

        Self::get_api_key_in(pool, crate::secrets::vault(), provider).await
    }

    async fn get_api_key_in(
        pool: &SqlitePool,
        vault: Option<&Vault>,
        provider: &str,
    ) -> std::result::Result<Option<String>, sqlx::Error> {
        let Some(api_key_column) = summary_key_column(provider)? else {
            return Ok(None);
        };
        let query = format!("SELECT {} FROM settings WHERE id = '1' LIMIT 1", api_key_column);
        // A value in the database is the latest one: it is there because the vault refused it.
        let saved: Option<String> = sqlx::query_scalar(&query).fetch_optional(pool).await?.flatten();
        match saved.filter(|key| !key.is_empty()) {
            Some(key) => Ok(Some(key)),
            None => Ok(load_secret(vault, &secret_name("summary", provider)).await),
        }
    }

    pub async fn get_transcript_config(
        pool: &SqlitePool,
    ) -> std::result::Result<Option<TranscriptSetting>, sqlx::Error> {
        let setting =
            sqlx::query_as::<_, TranscriptSetting>("SELECT * FROM transcript_settings LIMIT 1")
                .fetch_optional(pool)
                .await?;
        Ok(setting)

    }

    pub async fn save_transcript_config(
        pool: &SqlitePool,
        provider: &str,
        model: &str,
    ) -> std::result::Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            INSERT INTO transcript_settings (id, provider, model)
            VALUES ('1', $1, $2)
            ON CONFLICT(id) DO UPDATE SET
                provider = excluded.provider,
                model = excluded.model
            "#,
        )
        .bind(provider)
        .bind(model)
        .execute(pool)
        .await?;

        Ok(())
    }

    pub async fn save_transcript_api_key(
        pool: &SqlitePool,
        provider: &str,
        api_key: &str,
    ) -> std::result::Result<(), sqlx::Error> {
        let Some(api_key_column) = transcript_key_column(provider)? else {
            return Ok(());
        };
        let _guard = KEYS.lock().await;
        let in_vault = store_secret(crate::secrets::vault(), &secret_name("transcript", provider), api_key).await;
        let query = format!(
            r#"
            INSERT INTO transcript_settings (id, provider, model, "{}")
            VALUES ('1', 'parakeet', '{}', $1)
            ON CONFLICT(id) DO UPDATE SET
                "{}" = $1
            "#,
            api_key_column, crate::config::DEFAULT_PARAKEET_MODEL, api_key_column
        );
        sqlx::query(&query).bind((!in_vault).then_some(api_key)).execute(pool).await?;

        Ok(())
    }

    pub async fn get_transcript_api_key(
        pool: &SqlitePool,
        provider: &str,
    ) -> std::result::Result<Option<String>, sqlx::Error> {
        let Some(api_key_column) = transcript_key_column(provider)? else {
            return Ok(None);
        };
        let query = format!("SELECT {} FROM transcript_settings WHERE id = '1' LIMIT 1", api_key_column);
        let saved: Option<String> = sqlx::query_scalar(&query).fetch_optional(pool).await?.flatten();
        match saved.filter(|key| !key.is_empty()) {
            Some(key) => Ok(Some(key)),
            None => Ok(load_secret(crate::secrets::vault(), &secret_name("transcript", provider)).await),
        }
    }

    pub async fn delete_api_key(
        pool: &SqlitePool,
        provider: &str,
    ) -> std::result::Result<(), sqlx::Error> {
        // Custom OpenAI uses JSON config - clear the entire config
        if provider == "custom-openai" {
            forget_secret(crate::secrets::vault(), CUSTOM_OPENAI_SECRET).await?;
            sqlx::query("UPDATE settings SET customOpenAIConfig = NULL WHERE id = '1'")
                .execute(pool)
                .await?;
            return Ok(());
        }

        let Some(api_key_column) = summary_key_column(provider)? else {
            return Ok(());
        };
        forget_secret(crate::secrets::vault(), &secret_name("summary", provider)).await?;
        let query = format!("UPDATE settings SET {} = NULL WHERE id = '1'", api_key_column);
        sqlx::query(&query).execute(pool).await?;

        Ok(())
    }

    // ===== CUSTOM OPENAI CONFIG METHODS =====

    /// Gets the custom OpenAI configuration from JSON
    ///
    /// # Returns
    /// * `Ok(Some(CustomOpenAIConfig))` - Config exists and is valid JSON
    /// * `Ok(None)` - No config stored
    /// * `Err(sqlx::Error)` - Database error
    pub async fn get_custom_openai_config(
        pool: &SqlitePool,
    ) -> std::result::Result<Option<CustomOpenAIConfig>, sqlx::Error> {
        Ok(Self::read_custom_openai_config(pool, crate::secrets::vault()).await?.0)
    }

    /// The same, for the settings screen: remembers whether the key it shows was really read.
    pub async fn get_custom_openai_config_to_edit(
        pool: &SqlitePool,
    ) -> std::result::Result<Option<CustomOpenAIConfig>, sqlx::Error> {
        let (config, unread) = Self::read_custom_openai_config(pool, crate::secrets::vault()).await?;
        CUSTOM_KEY_UNREAD.store(unread, std::sync::atomic::Ordering::SeqCst);
        Ok(config)
    }

    /// The second value is true when there may be a key that the vault did not hand over.
    async fn read_custom_openai_config(
        pool: &SqlitePool,
        vault: Option<&Vault>,
    ) -> std::result::Result<(Option<CustomOpenAIConfig>, bool), sqlx::Error> {
        use sqlx::Row;

        let row = sqlx::query(
            r#"
            SELECT customOpenAIConfig
            FROM settings
            WHERE id = '1'
            LIMIT 1
            "#
        )
        .fetch_optional(pool)
        .await?;

        match row {
            Some(record) => {
                let config_json: Option<String> = record.get("customOpenAIConfig");

                if let Some(json) = config_json {
                    // Parse JSON into CustomOpenAIConfig
                    let mut config: CustomOpenAIConfig = serde_json::from_str(&json)
                        .map_err(|e| sqlx::Error::Protocol(
                            format!("Invalid JSON in customOpenAIConfig: {}", e).into()
                        ))?;
                    let mut unread = false;
                    if config.api_key.as_deref().unwrap_or_default().is_empty() {
                        let read = read_secret(vault, CUSTOM_OPENAI_SECRET).await;
                        unread = read.is_err();
                        config.api_key = read.unwrap_or_default();
                    }

                    Ok((Some(config), unread))
                } else {
                    Ok((None, false))
                }
            }
            None => Ok((None, false)),
        }
    }

    /// Server of the providers that speak the OpenAI protocol at an address of their own:
    /// the user's server, or Meetily Plus. The two are kept apart, so turning Plus on does
    /// not erase the server the user had set.
    pub async fn get_openai_compatible_server(
        pool: &SqlitePool,
        provider: &str,
    ) -> std::result::Result<Option<CustomOpenAIConfig>, sqlx::Error> {
        match provider.trim().to_ascii_lowercase().as_str() {
            "custom-openai" => Self::get_custom_openai_config(pool).await,
            crate::meetily_plus::PROVIDER => Ok(Some(CustomOpenAIConfig {
                endpoint: crate::meetily_plus::API_BASE.to_string(),
                api_key: Self::get_api_key(pool, crate::meetily_plus::PROVIDER).await?,
                model: crate::meetily_plus::MODEL.to_string(),
                max_tokens: None,
                temperature: None,
                top_p: None,
            })),
            _ => Ok(None),
        }
    }

    /// Saves the custom OpenAI configuration as JSON
    ///
    /// # Arguments
    /// * `pool` - Database connection pool
    /// * `config` - CustomOpenAIConfig to save (includes endpoint, apiKey, model, maxTokens, temperature, topP)
    ///
    /// # Returns
    /// * `Ok(())` - Config saved successfully
    /// * `Err(sqlx::Error)` - Database or JSON serialization error
    pub async fn save_custom_openai_config(
        pool: &SqlitePool,
        config: &CustomOpenAIConfig,
    ) -> std::result::Result<(), sqlx::Error> {
        let unread = CUSTOM_KEY_UNREAD.load(std::sync::atomic::Ordering::SeqCst);
        Self::save_custom_openai_config_in(pool, crate::secrets::vault(), config, unread).await?;
        if config.api_key.as_deref().is_some_and(|key| !key.is_empty()) {
            CUSTOM_KEY_UNREAD.store(false, std::sync::atomic::Ordering::SeqCst);
        }
        Ok(())
    }

    /// `unread`: the user edited a screen that could not show the saved key.
    async fn save_custom_openai_config_in(
        pool: &SqlitePool,
        vault: Option<&Vault>,
        config: &CustomOpenAIConfig,
        unread: bool,
    ) -> std::result::Result<(), sqlx::Error> {
        let _guard = KEYS.lock().await;
        let mut stored = config.clone();
        match config.api_key.as_deref().filter(|key| !key.is_empty()) {
            Some(key) => {
                if store_secret(vault, CUSTOM_OPENAI_SECRET, key).await {
                    stored.api_key = None;
                }
            }
            None if unread => {
                log::warn!("The key of the custom server was kept: it could not be read before");
            }
            // The user cleared the field: a server may need no key.
            None => forget_secret(vault, CUSTOM_OPENAI_SECRET).await?,
        }

        // Serialize config to JSON
        let config_json = serde_json::to_string(&stored)
            .map_err(|e| sqlx::Error::Protocol(
                format!("Failed to serialize config to JSON: {}", e).into()
            ))?;

        // Upsert into settings table
        sqlx::query(
            r#"
            INSERT INTO settings (id, provider, model, whisperModel, customOpenAIConfig)
            VALUES ('1', 'custom-openai', $1, 'large-v3', $2)
            ON CONFLICT(id) DO UPDATE SET
                customOpenAIConfig = excluded.customOpenAIConfig
            "#,
        )
        .bind(&config.model)
        .bind(config_json)
        .execute(pool)
        .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::testing;

    async fn database() -> (tempfile::TempDir, SqlitePool) {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("teste.sqlite");
        let manager = crate::database::manager::DatabaseManager::new(path.to_str().unwrap(), "").await.unwrap();
        (folder, manager.pool().clone())
    }

    async fn column(pool: &SqlitePool, table: &str, column: &str) -> Option<String> {
        sqlx::query_scalar(&format!("SELECT \"{column}\" FROM {table} WHERE id = '1'")).fetch_one(pool).await.unwrap()
    }

    #[tokio::test]
    async fn keys_of_earlier_versions_move_to_the_vault_and_leave_the_file() {
        let (folder, pool) = database().await;
        SettingsRepository::save_api_key_in(&pool, None, "openai", "chave-antiga-openai").await.unwrap();
        sqlx::query("INSERT INTO transcript_settings (id, provider, model, groqApiKey) VALUES ('1', 'groq', 'm', 'chave-antiga-groq')")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("UPDATE settings SET customOpenAIConfig = ?")
            .bind(r#"{"endpoint":"http://localhost:8000/v1","apiKey":"chave-antiga-servidor","model":"meu"}"#)
            .execute(&pool)
            .await
            .unwrap();

        assert!(keys_on_disk(folder.path()), "the check below would prove nothing");

        let vault = testing::memory();
        assert_eq!(move_keys_to_vault(&pool, &vault).await.unwrap(), 3);
        assert_eq!(vault.get("summary/openai").await.unwrap().as_deref(), Some("chave-antiga-openai"));
        assert_eq!(vault.get("transcript/groq").await.unwrap().as_deref(), Some("chave-antiga-groq"));
        assert_eq!(vault.get(CUSTOM_OPENAI_SECRET).await.unwrap().as_deref(), Some("chave-antiga-servidor"));
        assert_eq!(column(&pool, "settings", "openaiApiKey").await, None);
        let server = column(&pool, "settings", "customOpenAIConfig").await.unwrap();
        assert!(server.contains("http://localhost:8000/v1") && !server.contains("chave-antiga"), "{server}");
        assert_eq!(
            SettingsRepository::get_api_key_in(&pool, Some(&vault), "openai").await.unwrap().as_deref(),
            Some("chave-antiga-openai")
        );
        assert_eq!(move_keys_to_vault(&pool, &vault).await.unwrap(), 0);

        pool.close().await;
        assert!(!keys_on_disk(folder.path()));
    }

    /// The write-ahead log can vanish while the folder is read: a missing file has no key.
    fn keys_on_disk(folder: &std::path::Path) -> bool {
        std::fs::read_dir(folder)
            .unwrap()
            .filter_map(|entry| std::fs::read(entry.unwrap().path()).ok())
            .any(|bytes| bytes.windows(12).any(|part| part == b"chave-antiga"))
    }

    #[tokio::test]
    async fn a_vault_that_refuses_leaves_the_key_in_the_database() {
        let (_folder, pool) = database().await;
        SettingsRepository::save_api_key_in(&pool, None, "claude", "minha-chave").await.unwrap();
        let vault = testing::broken();
        assert_eq!(move_keys_to_vault(&pool, &vault).await.unwrap(), 0);
        assert_eq!(
            SettingsRepository::get_api_key_in(&pool, Some(&vault), "claude").await.unwrap().as_deref(),
            Some("minha-chave")
        );
        SettingsRepository::save_api_key_in(&pool, Some(&vault), "claude", "outra-chave").await.unwrap();
        assert_eq!(column(&pool, "settings", "anthropicApiKey").await.as_deref(), Some("outra-chave"));
    }

    #[tokio::test]
    async fn a_key_the_screen_could_not_read_survives_a_save() {
        let (_folder, pool) = database().await;
        let vault = testing::memory();
        let mut config = CustomOpenAIConfig {
            endpoint: "http://localhost:8000/v1".into(),
            api_key: Some("do-usuario".into()),
            model: "meu-modelo".into(),
            max_tokens: None,
            temperature: None,
            top_p: None,
        };
        SettingsRepository::save_custom_openai_config_in(&pool, Some(&vault), &config, false).await.unwrap();

        let (shown, unread) = SettingsRepository::read_custom_openai_config(&pool, Some(&testing::broken())).await.unwrap();
        assert!(unread && shown.unwrap().api_key.is_none());
        config.api_key = None;
        SettingsRepository::save_custom_openai_config_in(&pool, Some(&vault), &config, true).await.unwrap();
        let (shown, unread) = SettingsRepository::read_custom_openai_config(&pool, Some(&vault)).await.unwrap();
        assert!(!unread);
        assert_eq!(shown.unwrap().api_key.as_deref(), Some("do-usuario"));

        // Shown and then cleared by the user: that one goes.
        SettingsRepository::save_custom_openai_config_in(&pool, Some(&vault), &config, false).await.unwrap();
        assert_eq!(vault.get(CUSTOM_OPENAI_SECRET).await.unwrap(), None);
    }

    #[tokio::test]
    async fn turning_plus_on_keeps_the_server_the_user_had() {
        let (_folder, pool) = database().await;
        let mine = CustomOpenAIConfig {
            endpoint: "http://localhost:8000/v1".into(),
            api_key: Some("do-usuario".into()),
            model: "meu-modelo".into(),
            max_tokens: Some(900),
            temperature: None,
            top_p: None,
        };
        SettingsRepository::save_custom_openai_config(&pool, &mine).await.unwrap();
        SettingsRepository::save_api_key(&pool, "meetily-plus", "TRIAL-1").await.unwrap();
        SettingsRepository::save_model_config(&pool, "meetily-plus", "meetily-plus-fast", "large-v3", None).await.unwrap();

        let plus = SettingsRepository::get_openai_compatible_server(&pool, "meetily-plus").await.unwrap().unwrap();
        assert_eq!(plus.endpoint, crate::meetily_plus::API_BASE);
        assert_eq!(plus.api_key.as_deref(), Some("TRIAL-1"));
        let kept = SettingsRepository::get_openai_compatible_server(&pool, "custom-openai").await.unwrap().unwrap();
        assert_eq!((kept.endpoint, kept.api_key, kept.model), (mine.endpoint, mine.api_key, mine.model));
        assert!(SettingsRepository::get_openai_compatible_server(&pool, "openai").await.unwrap().is_none());
    }
}
