//! Teste de gravação sem pessoa. Só existe de verdade em builds com
//! `--features teste-gravacao`: com `MEETILY_TESTE_AUDIO=<pasta>`, o app grava
//! `mic.wav` e `system.wav` dessa pasta no lugar do microfone e do som do
//! sistema, passa pelo mesmo caminho do botão de gravar, escreve
//! `resultado.json` na pasta e fecha. Nas versões publicadas nada disso entra.

/// Há um teste de gravação em andamento neste processo.
pub fn active() -> bool {
    #[cfg(feature = "teste-gravacao")]
    return enabled::dir().is_some();
    #[cfg(not(feature = "teste-gravacao"))]
    false
}

#[cfg(feature = "teste-gravacao")]
pub use enabled::*;

#[cfg(feature = "teste-gravacao")]
mod enabled {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;

    use anyhow::{Context, Result};
    use tauri::{AppHandle, Manager, Runtime};
    use tokio::sync::mpsc;
    use tokio::task::JoinHandle;

    use crate::audio::decoder::decode_audio_file;
    use crate::audio::devices::{AudioDevice, DeviceType};
    use crate::audio::pipeline::AudioCapture;
    use crate::audio::recording_state::{AudioChunk, DeviceType as Role, RecordingState};

    pub fn dir() -> Option<PathBuf> {
        std::env::var_os("MEETILY_TESTE_AUDIO").map(PathBuf::from)
    }

    fn wav(name: &str) -> PathBuf {
        dir().unwrap_or_default().join(name)
    }

    /// Os dois "aparelhos" do teste, no lugar dos do computador.
    pub fn devices() -> (Option<Arc<AudioDevice>>, Option<Arc<AudioDevice>>) {
        let device = |name: &str, kind| Some(Arc::new(AudioDevice::new(name.into(), kind)));
        (
            device("Teste de gravação (microfone)", DeviceType::Input),
            device("Teste de gravação (sistema)", DeviceType::Output),
        )
    }

    /// Entrega o arquivo ao mesmo `AudioCapture` dos aparelhos reais, em tempo
    /// real, e depois silêncio até a gravação parar.
    pub fn spawn(
        device: Arc<AudioDevice>,
        state: Arc<RecordingState>,
        role: Role,
        recording_sender: Option<mpsc::UnboundedSender<AudioChunk>>,
    ) -> Result<JoinHandle<()>> {
        let path = wav(if matches!(role, Role::Microphone) { "mic.wav" } else { "system.wav" });
        let audio = decode_audio_file(&path).with_context(|| path.display().to_string())?;
        let step = (audio.sample_rate as usize / 50) * audio.channels as usize;
        let capture = AudioCapture::new(device, state, audio.sample_rate, audio.channels, role, recording_sender);
        Ok(tokio::spawn(async move {
            let silence = vec![0.0; step];
            let mut chunks = audio.samples.chunks(step);
            let mut tick = tokio::time::interval(Duration::from_millis(20));
            loop {
                tick.tick().await;
                capture.process_audio_data(chunks.next().unwrap_or(&silence));
            }
        }))
    }

    /// Roda o teste inteiro e fecha o app.
    pub async fn drive<R: Runtime>(app: AppHandle<R>) {
        let Some(folder) = dir() else { return };
        let report = match run(&app).await {
            Ok(report) => report,
            Err(error) => serde_json::json!({ "ok": false, "erro": format!("{error:#}") }),
        };
        let code = if report["ok"] == true { 0 } else { 1 };
        if let Err(error) = std::fs::write(folder.join("resultado.json"), format!("{report:#}")) {
            log::error!("Teste de gravação: não escreveu o resultado: {error}");
        }
        app.exit(code);
    }

    async fn run<R: Runtime>(app: &AppHandle<R>) -> Result<serde_json::Value> {
        let seconds = ["mic.wav", "system.wav"]
            .iter()
            .map(|name| decode_audio_file(&wav(name)).map(|audio| audio.duration_seconds))
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .fold(0.0, f64::max);

        // A tela precisa estar de pé: o início passa por ela, como no botão.
        tokio::time::sleep(Duration::from_secs(20)).await;
        let pool = app.state::<crate::state::AppState>().db_manager.pool().clone();
        let before: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM meetings").fetch_one(&pool).await?;

        crate::app_menu::run_command(app, "toggle_recording");
        wait_for(60, "a gravação começar", || async { crate::audio::recording_commands::is_recording().await }).await?;
        // `MEETILY_TESTE_FECHAR=<segundos>` fecha o app no meio da gravação, como o
        // "Encerrar" do menu. O que ficou salvo é conferido por quem rodou.
        if let Some(after) = std::env::var("MEETILY_TESTE_FECHAR").ok().and_then(|v| v.parse::<u64>().ok()) {
            tokio::time::sleep(Duration::from_secs(after)).await;
            app.exit(0);
            std::future::pending::<()>().await;
        }
        tokio::time::sleep(Duration::from_secs_f64(seconds + 5.0)).await;
        crate::app_menu::run_command(app, "toggle_recording");

        wait_for(900, "a reunião ser salva", || async {
            sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM meetings")
                .fetch_one(&pool)
                .await
                .is_ok_and(|count| count > before)
        })
        .await?;
        tokio::time::sleep(Duration::from_secs(20)).await;

        let (id, title): (String, String) =
            sqlx::query_as("SELECT id, title FROM meetings ORDER BY created_at DESC LIMIT 1").fetch_one(&pool).await?;
        let lines: Vec<(Option<String>, String)> = sqlx::query_as(
            "SELECT speaker, transcript FROM transcripts WHERE meeting_id = ? ORDER BY audio_start_time",
        )
        .bind(&id)
        .fetch_all(&pool)
        .await?;
        let transcript: Vec<_> = lines
            .iter()
            .map(|(speaker, text)| serde_json::json!({ "quem": speaker, "texto": text }))
            .collect();
        Ok(serde_json::json!({ "ok": !lines.is_empty(), "titulo": title, "segundos": seconds, "trechos": transcript }))
    }

    async fn wait_for<F, Fut>(seconds: u64, what: &str, mut ready: F) -> Result<()>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = bool>,
    {
        for _ in 0..seconds {
            if ready().await {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        anyhow::bail!("passou o tempo esperando {what}")
    }
}
