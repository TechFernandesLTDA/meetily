//! Meetily Plus: the optional cloud AI of Tech Fernandes.
//!
//! Everything that runs on this computer stays free and never comes here. This module only
//! talks to the server when the user starts the trial, uses a key or asks for the usage;
//! the summaries themselves go through `llm_client`, as with any other provider. The key
//! stays on this side: the window only learns whether there is one.

use std::future::Future;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::database::repositories::setting::SettingsRepository;
use crate::state::AppState;

pub const PROVIDER: &str = "meetily-plus";
pub const API_BASE: &str = "https://techfernandes.com.br/api/meetily/v1";
pub const MODEL: &str = "meetily-plus-fast";
pub const MEETING_HEADER: &str = "X-Meetily-Meeting-Id";

const TIMEOUT: Duration = Duration::from_secs(20);
const OFFLINE: &str = "Não foi possível falar com o servidor da Tech Fernandes. Confira a internet e tente de novo.";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Usage {
    pub plan: String,
    pub tokens_used: u64,
    pub token_quota: Option<u64>,
    pub tokens_remaining: Option<u64>,
    pub meetings_used: u64,
    pub meetings_quota: Option<u64>,
    pub meetings_remaining: Option<u64>,
    pub expires_at: Option<String>,
}

impl Default for Usage {
    fn default() -> Self {
        Self {
            plan: "trial".into(),
            tokens_used: 0,
            token_quota: None,
            tokens_remaining: None,
            meetings_used: 0,
            meetings_quota: None,
            meetings_remaining: None,
            expires_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlusStatus {
    pub has_key: bool,
    pub usage: Option<Usage>,
    /// Why the usage could not be read, in pt-BR. The key stays saved.
    pub problem: Option<String>,
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        // The key goes in a header: it must not follow a redirect to another address.
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| OFFLINE.to_string())
}

fn refusal(status: reqwest::StatusCode, code: &str) -> String {
    match (status.as_u16(), code) {
        (_, "trial_ip_limit") => "Muitos testes começaram nesta rede hoje. Tente de novo amanhã.".into(),
        (401, _) => "Esta chave não existe. Confira se ela foi copiada inteira.".into(),
        (403, _) => "Esta chave venceu, foi encerrada ou não é do Meetily Plus.".into(),
        (429, _) => "O servidor recebeu pedidos demais. Tente de novo em alguns minutos.".into(),
        (500..=599, _) => "O servidor da Tech Fernandes está fora do ar. Tente de novo mais tarde.".into(),
        _ => format!("O servidor recusou o pedido ({}).", status.as_u16()),
    }
}

async fn read_json(response: Result<reqwest::Response, reqwest::Error>) -> Result<serde_json::Value, String> {
    let response = response.map_err(|_| OFFLINE.to_string())?;
    let status = response.status();
    let body: serde_json::Value = response.json().await.unwrap_or_default();
    if status.is_success() && body["ok"].as_bool() == Some(true) {
        return Ok(body);
    }
    Err(refusal(status, body["error"].as_str().unwrap_or_default()))
}

async fn fetch_usage(base: &str, key: &str) -> Result<Usage, String> {
    let body = read_json(client()?.get(format!("{base}/usage")).bearer_auth(key).send().await).await?;
    serde_json::from_value(body).map_err(|_| "O servidor respondeu de um jeito inesperado.".to_string())
}

async fn request_trial(base: &str, device: &str) -> Result<(String, Usage), String> {
    let request = client()?.post(format!("{base}/trial")).json(&serde_json::json!({ "device_hash": device }));
    let body = read_json(request.send().await).await?;
    let key = body["api_key"].as_str().map(str::trim).filter(|key| !key.is_empty());
    let key = key.ok_or("O servidor respondeu de um jeito inesperado.")?.to_string();
    let mut usage: Usage = serde_json::from_value(body["usage"].clone()).unwrap_or_default();
    usage.expires_at = body["expires_at"].as_str().map(str::to_string);
    Ok((key, usage))
}

// ---------------------------------------------------------------------------
// This computer
// ---------------------------------------------------------------------------

/// SHA-256 with a prefix of its own: the server recognizes the same computer asking for a
/// second trial, and cannot learn the identifier nor match it with another app's.
fn device_hash(identifier: &str) -> String {
    hex(&Sha256::digest(format!("meetily-plus-device-v1:{}", identifier.trim().to_ascii_lowercase())))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(target_os = "macos")]
fn device_identifier() -> Option<String> {
    let output = std::process::Command::new("/usr/sbin/ioreg").args(["-rd1", "-c", "IOPlatformExpertDevice"]).output().ok()?;
    value_after(&String::from_utf8_lossy(&output.stdout), "\"IOPlatformUUID\" = ")
}

#[cfg(target_os = "windows")]
fn device_identifier() -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = std::process::Command::new("reg")
        .args(["query", r"HKLM\SOFTWARE\Microsoft\Cryptography", "/v", "MachineGuid", "/reg:64"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    value_after(&String::from_utf8_lossy(&output.stdout), "REG_SZ")
}

#[cfg(target_os = "linux")]
fn device_identifier() -> Option<String> {
    ["/etc/machine-id", "/var/lib/dbus/machine-id"]
        .iter()
        .find_map(|path| std::fs::read_to_string(path).ok())
        .map(|id| id.trim().to_string())
        .filter(|id| id.len() >= 16)
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn value_after(text: &str, label: &str) -> Option<String> {
    let line = text.lines().find_map(|line| line.split_once(label))?.1;
    let value = line.trim().trim_matches('"').to_string();
    (value.len() >= 16).then_some(value)
}

// ---------------------------------------------------------------------------
// Which meeting a request belongs to
// ---------------------------------------------------------------------------

tokio::task_local! {
    static MEETING: String;
}

/// Runs `work` as part of one meeting. The trial counts meetings: without a reference the
/// server counts clock hours, and one meeting could use up several.
pub async fn for_meeting<F: Future>(meeting_id: &str, work: F) -> F::Output {
    let reference = hex(&Sha256::digest(format!("meetily-plus-meeting-v1:{meeting_id}")))[..32].to_string();
    MEETING.scope(reference, work).await
}

/// Hash of the current meeting, or one shared name for questions outside any meeting.
pub fn meeting_reference() -> String {
    MEETING.try_with(Clone::clone).unwrap_or_else(|_| "avulso".to_string())
}

pub fn is_plus_endpoint(endpoint: &str) -> bool {
    endpoint.trim_end_matches('/') == API_BASE
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

async fn save_key(state: &AppState, key: &str) -> Result<(), String> {
    SettingsRepository::save_api_key(state.db_manager.pool(), PROVIDER, key)
        .await
        .map_err(|_| "Não foi possível guardar a chave neste computador.".to_string())
}

#[tauri::command]
pub async fn meetily_plus_status(state: tauri::State<'_, AppState>) -> Result<PlusStatus, String> {
    let key = SettingsRepository::get_api_key(state.db_manager.pool(), PROVIDER).await.map_err(|e| e.to_string())?;
    let Some(key) = key else {
        return Ok(PlusStatus { has_key: false, usage: None, problem: None });
    };
    let (usage, problem) = match fetch_usage(API_BASE, &key).await {
        Ok(usage) => (Some(usage), None),
        Err(problem) => (None, Some(problem)),
    };
    Ok(PlusStatus { has_key: true, usage, problem })
}

/// Only when the user clicks to start the trial.
#[tauri::command]
pub async fn meetily_plus_start_trial(state: tauri::State<'_, AppState>) -> Result<PlusStatus, String> {
    let identifier = tokio::task::spawn_blocking(device_identifier).await.ok().flatten();
    let identifier = identifier.ok_or("Não foi possível identificar este computador para o teste grátis.")?;
    let (key, usage) = request_trial(API_BASE, &device_hash(&identifier)).await?;
    save_key(&state, &key).await?;
    Ok(PlusStatus { has_key: true, usage: Some(usage), problem: None })
}

/// Saves the key only after the server accepted it.
#[tauri::command]
pub async fn meetily_plus_use_key(state: tauri::State<'_, AppState>, key: String) -> Result<PlusStatus, String> {
    let key = key.trim().to_uppercase();
    if key.is_empty() {
        return Err("Cole a chave do Meetily Plus.".into());
    }
    let usage = fetch_usage(API_BASE, &key).await?;
    save_key(&state, &key).await?;
    Ok(PlusStatus { has_key: true, usage: Some(usage), problem: None })
}

/// Forgets the key on this computer. Nothing is cancelled on the server.
#[tauri::command]
pub async fn meetily_plus_remove_key(state: tauri::State<'_, AppState>) -> Result<(), String> {
    SettingsRepository::delete_api_key(state.db_manager.pool(), PROVIDER)
        .await
        .map_err(|_| "Não foi possível remover a chave deste computador.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Answers one request and returns what was asked.
    async fn serve(status: &'static str, body: &'static str) -> (String, tokio::task::JoinHandle<String>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let asked = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut buffer = [0u8; 4096];
            loop {
                let read = stream.read(&mut buffer).await.unwrap();
                request.extend_from_slice(&buffer[..read]);
                let text = String::from_utf8_lossy(&request);
                let complete = text.split_once("\r\n\r\n").is_some_and(|(head, sent)| {
                    let length = head.lines().find_map(|line| line.to_lowercase().strip_prefix("content-length: ").and_then(|n| n.parse().ok()));
                    sent.len() >= length.unwrap_or(0)
                });
                if read == 0 || complete {
                    break;
                }
            }
            let answer = format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
            stream.write_all(answer.as_bytes()).await.unwrap();
            String::from_utf8(request).unwrap()
        });
        (base, asked)
    }

    #[tokio::test]
    async fn the_trial_sends_only_the_hash_and_reads_the_key() {
        let (base, asked) = serve(
            "201 Created",
            r#"{"ok":true,"created":true,"api_key":"TRIAL-ABC","expires_at":"2027-01-10","usage":{"period":"lifetime","tokens_used":0,"token_quota":500000,"tokens_remaining":500000,"meetings_used":0,"meetings_quota":5,"meetings_remaining":5}}"#,
        )
        .await;
        let hash = device_hash("A1B2C3D4-0000-1111-2222-333344445555");
        let (key, usage) = request_trial(&base, &hash).await.unwrap();
        assert_eq!(key, "TRIAL-ABC");
        assert_eq!((usage.meetings_remaining, usage.expires_at.as_deref()), (Some(5), Some("2027-01-10")));
        let asked = asked.await.unwrap();
        assert!(asked.starts_with("POST /trial "));
        assert!(asked.contains(&hash) && !asked.contains("A1B2C3D4"), "{asked}");
    }

    #[tokio::test]
    async fn refusals_are_explained_and_a_redirect_is_not_followed() {
        for (status, body, expected) in [
            ("401 Unauthorized", r#"{"error":{"message":"Invalid API key"}}"#, "não existe"),
            ("403 Forbidden", r#"{"error":{"message":"Key inactive"}}"#, "venceu"),
            ("503 Service Unavailable", "oops", "fora do ar"),
            ("302 Found", "{}", "recusou"),
        ] {
            let (base, _asked) = serve(status, body).await;
            let error = fetch_usage(&base, "TF-1").await.unwrap_err();
            assert!(error.contains(expected), "{status}: {error}");
        }
        let (base, _asked) = serve("429 Too Many Requests", r#"{"ok":false,"error":"trial_ip_limit"}"#).await;
        assert!(request_trial(&base, "x").await.unwrap_err().contains("amanhã"));
        assert_eq!(fetch_usage("http://127.0.0.1:9", "TF-1").await.unwrap_err(), OFFLINE);
    }

    #[test]
    fn the_device_hash_is_stable_and_hides_the_identifier() {
        let hash = device_hash("ABCDEF00-1234\n");
        assert_eq!(hash, device_hash("abcdef00-1234"));
        assert_eq!(hash.len(), 64);
        assert_ne!(hash, device_hash("abcdef00-1235"));
        assert_eq!(
            value_after("  | {\n  |   \"IOPlatformUUID\" = \"A1B2C3D4-0000-1111-2222-333344445555\"\n", "\"IOPlatformUUID\" = ").as_deref(),
            Some("A1B2C3D4-0000-1111-2222-333344445555")
        );
        assert_eq!(value_after("nada aqui", "REG_SZ"), None);
    }

    #[test]
    fn this_computer_has_an_identifier() {
        if cfg!(target_os = "macos") {
            assert!(device_identifier().is_some());
        }
    }

    #[tokio::test]
    async fn requests_of_one_meeting_share_a_reference_that_hides_its_id() {
        let first = for_meeting("meeting-1", async { meeting_reference() }).await;
        assert_eq!(first, for_meeting("meeting-1", async { meeting_reference() }).await);
        assert_ne!(first, for_meeting("meeting-2", async { meeting_reference() }).await);
        assert!(!first.contains("meeting"));
        assert_eq!(meeting_reference(), "avulso");
    }
}
