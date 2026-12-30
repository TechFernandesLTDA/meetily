use std::sync::{Arc, Mutex};
use tokio::sync::Mutex as AsyncMutex;
use anyhow::Result;
use log::{info, warn, error};
use tauri::{AppHandle, Runtime, Emitter};
use tokio::sync::mpsc;
use serde::{Serialize, Deserialize};
use std::path::PathBuf;

use super::recording_state::AudioChunk;
use super::incremental_saver::IncrementalAudioSaver;

/// Structured transcript segment for JSON export
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranscriptSegment {
    pub id: String,
    pub text: String,
    pub audio_start_time: f64, // Seconds from recording start
    pub audio_end_time: f64,   // Seconds from recording start
    pub duration: f64,          // Segment duration in seconds
    pub display_time: String,   // Formatted time for display like "[02:15]"
    pub confidence: f32,
    pub sequence_id: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker_key: Option<String>,
}

/// Meeting metadata structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeetingMetadata {
    pub version: String,
    pub meeting_id: Option<String>,
    pub meeting_name: Option<String>,
    pub created_at: String,
    pub completed_at: Option<String>,
    pub duration_seconds: Option<f64>,
    pub devices: DeviceInfo,
    pub audio_file: String,
    pub transcript_file: String,
    pub sample_rate: u32,
    pub status: String,  // "recording", "completed", "error"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub microphone: Option<String>,
    pub system_audio: Option<String>,
}

/// New recording saver using incremental saving strategy
pub struct RecordingSaver {
    incremental_saver: Option<Arc<AsyncMutex<IncrementalAudioSaver>>>,
    base_folder: Option<PathBuf>,
    meeting_folder: Option<PathBuf>,
    meeting_name: Option<String>,
    metadata: Option<MeetingMetadata>,
    transcript_segments: Arc<Mutex<Vec<TranscriptSegment>>>,
    is_saving: Arc<Mutex<bool>>,
    accumulation_task: Option<tokio::task::JoinHandle<()>>,
}

impl RecordingSaver {
    pub fn new() -> Self {
        Self {
            incremental_saver: None,
            base_folder: None,
            meeting_folder: None,
            meeting_name: None,
            metadata: None,
            transcript_segments: Arc::new(Mutex::new(Vec::new())),
            is_saving: Arc::new(Mutex::new(false)),
            accumulation_task: None,
        }
    }

    /// Sets the configured base folder where the meeting directory will be created.
    pub fn set_base_folder(&mut self, folder: PathBuf) {
        self.base_folder = Some(folder);
    }

    /// Set the meeting name for this recording session
    pub fn set_meeting_name(&mut self, name: Option<String>) {
        self.meeting_name = name;
    }

    /// Set device information in metadata
    pub fn set_device_info(&mut self, mic_name: Option<String>, sys_name: Option<String>) {
        if let Some(ref mut metadata) = self.metadata {
            metadata.devices.microphone = mic_name;
            metadata.devices.system_audio = sys_name;

            // Write updated metadata to disk if folder exists
            if let Some(folder) = &self.meeting_folder {
                let metadata_clone = metadata.clone();
                if self.write_metadata(folder, &metadata_clone).is_err() {
                    warn!("Failed to update metadata with device info");
                }
            }
        }
    }

    /// Add or update a structured transcript segment (upserts based on sequence_id)
    /// Also saves incrementally to disk
    pub fn add_transcript_segment(&self, segment: TranscriptSegment) {
        if let Ok(mut segments) = self.transcript_segments.lock() {
            // Check if segment with same sequence_id exists (update it)
            // Updates almost always hit one of the latest segments, so the
            // search starts from the end.
            let total = segments.len();
            if let Some(existing) = segments.iter_mut().rev().find(|s| s.sequence_id == segment.sequence_id) {
                perf_debug!("Updated transcript segment {} (seq: {}) - total segments: {}",
                      segment.id, segment.sequence_id, total);
                *existing = segment;
            } else {
                // New segment, add it
                perf_debug!("Added new transcript segment {} (seq: {}) - total segments: {}",
                      segment.id, segment.sequence_id, segments.len() + 1);
                segments.push(segment);
            }
        } else {
            error!("Failed to lock transcript segments for adding segment {}", segment.id);
        }

        // NEW: Save incrementally to disk
        if let Some(folder) = &self.meeting_folder {
            if self.write_transcripts_json(folder).is_err() {
                warn!("Failed to write incremental transcript update");
            }
        }
    }

    /// Legacy method for backward compatibility - converts text to basic segment
    pub fn add_transcript_chunk(&self, text: String) {
        let segment = TranscriptSegment {
            id: format!("seg_{}", chrono::Utc::now().timestamp_millis()),
            text,
            audio_start_time: 0.0,
            audio_end_time: 0.0,
            duration: 0.0,
            display_time: "[00:00]".to_string(),
            confidence: 1.0,
            sequence_id: 0,
            speaker: None,
            speaker_key: None,
        };
        self.add_transcript_segment(segment);
    }

    /// Start accumulation with optional incremental saving
    ///
    /// # Arguments
    /// * `auto_save` - If true, creates checkpoints and enables saving. If false, audio chunks are discarded.
    pub fn start_accumulation(
        &mut self,
        auto_save: bool,
        mut receiver: mpsc::UnboundedReceiver<AudioChunk>,
    ) {
        if auto_save {
            info!("Initializing incremental audio saver for recording (auto-save ENABLED)");
        } else {
            info!("Starting recording without audio saving (auto-save DISABLED - transcripts only)");
        }

        // Initialize meeting folder and incremental saver ONLY if auto_save is enabled
        if auto_save {
            if let Some(name) = self.meeting_name.clone() {
                match self.initialize_meeting_folder(&name, true) {
                    Ok(()) => info!("Successfully initialized meeting folder with checkpoints"),
                    Err(_) => {
                        error!("Failed to initialize recording storage");
                        // Continue anyway - will use fallback flat structure
                    }
                }
            }
        } else {
            // When auto_save is false, still create meeting folder for transcripts/metadata
            // but skip .checkpoints directory
            if let Some(name) = self.meeting_name.clone() {
                match self.initialize_meeting_folder(&name, false) {
                    Ok(()) => info!("Successfully initialized meeting folder (transcripts only)"),
                    Err(_) => {
                        error!("Failed to initialize recording storage");
                    }
                }
            }
        }

        // Set saving flag BEFORE spawning so the task never observes false and exits early
        if let Ok(mut is_saving) = self.is_saving.lock() {
            *is_saving = true;
        }

        // Drain the entire channel until the pipeline closes it during shutdown so the
        // last flushed seconds are never dropped before finalizing.
        let incremental_saver_arc = self.incremental_saver.clone();
        let save_audio = auto_save;

        let handle = tokio::spawn(async move {
            info!("Recording saver accumulation task started (save_audio: {})", save_audio);

            while let Some(chunk) = receiver.recv().await {
                // Only process audio chunks if auto_save is enabled
                if save_audio {
                    // Add chunk to incremental saver
                    if let Some(saver_arc) = &incremental_saver_arc {
                        let mut saver_guard = saver_arc.lock().await;
                        if saver_guard.add_chunk(chunk).is_err() {
                            error!("Failed to add chunk to incremental saver");
                        }
                    } else {
                        error!("Incremental saver not available while accumulating");
                    }
                } else {
                    // auto_save is false: discard audio chunk (no-op)
                    // Transcription already happened in the pipeline before this point
                }
            }

            info!("Recording saver accumulation task ended");
        });
        self.accumulation_task = Some(handle);
    }

    /// Initialize meeting folder structure and metadata
    ///
    /// # Arguments
    /// * `meeting_name` - Name of the meeting
    /// * `create_checkpoints` - Whether to create .checkpoints/ directory and IncrementalAudioSaver
    fn initialize_meeting_folder(&mut self, meeting_name: &str, create_checkpoints: bool) -> Result<()> {
        let default_folder = super::recording_preferences::get_default_recordings_folder();
        self.initialize_meeting_folder_with_default(meeting_name, create_checkpoints, &default_folder)
    }

    fn initialize_meeting_folder_with_default(
        &mut self,
        meeting_name: &str,
        create_checkpoints: bool,
        default_folder: &PathBuf,
    ) -> Result<()> {
        // Use configured save folder from preferences, falling back to default if empty or unavailable.
        let meeting_folder = super::recording_preferences::create_meeting_folder_with_fallback(
            self.base_folder.as_ref(),
            default_folder,
            meeting_name,
            create_checkpoints,
        )?;

        // Only initialize incremental saver if checkpoints are needed (auto_save is true)
        if create_checkpoints {
            let incremental_saver = IncrementalAudioSaver::new(meeting_folder.clone(), 48000)?;
            self.incremental_saver = Some(Arc::new(AsyncMutex::new(incremental_saver)));
            info!("Incremental audio saver initialized");
        } else {
            info!("⚠️  Skipped incremental audio saver (auto-save disabled)");
        }

        // Create initial metadata
        let metadata = MeetingMetadata {
            version: "1.0".to_string(),
            meeting_id: None,  // Will be set by backend
            meeting_name: Some(meeting_name.to_string()),
            created_at: chrono::Utc::now().to_rfc3339(),
            completed_at: None,
            duration_seconds: None,
            devices: DeviceInfo {
                microphone: None,  // Could be enhanced to store actual device names
                system_audio: None,
            },
            audio_file: if create_checkpoints { "audio.mp4".to_string() } else { "".to_string() },
            transcript_file: "transcripts.json".to_string(),
            sample_rate: 48000,
            status: "recording".to_string(),
        };

        // Write initial metadata.json
        self.write_metadata(&meeting_folder, &metadata)?;

        self.meeting_folder = Some(meeting_folder);
        self.metadata = Some(metadata);

        Ok(())
    }

    /// Write metadata.json to disk (atomic write with temp file)
    fn write_metadata(&self, folder: &PathBuf, metadata: &MeetingMetadata) -> Result<()> {
        let metadata_path = folder.join("metadata.json");
        let temp_path = folder.join(".metadata.json.tmp");

        let json_string = serde_json::to_string_pretty(metadata)?;
        std::fs::write(&temp_path, json_string)?;
        std::fs::rename(&temp_path, &metadata_path)?;  // Atomic

        Ok(())
    }

    /// Write transcripts.json to disk (atomic write with temp file and validation)
    ///
    /// PERFORMANCE: this runs after every transcript segment. The segments are
    /// serialized straight from the locked Vec into bytes (no deep clone, no
    /// intermediate `serde_json::Value` tree, compact JSON), and the lock is
    /// released before any disk I/O.
    fn write_transcripts_json(&self, folder: &PathBuf) -> Result<()> {
        #[derive(Serialize)]
        struct TranscriptsFile<'a> {
            version: &'static str,
            segments: &'a [TranscriptSegment],
            last_updated: String,
            total_segments: usize,
        }

        let (bytes, total) = {
            let Ok(segments) = self.transcript_segments.lock() else {
                error!("Failed to lock transcript segments for writing");
                return Err(anyhow::anyhow!("Failed to lock transcript segments"));
            };
            let file = TranscriptsFile {
                version: "1.0",
                segments: &segments,
                last_updated: chrono::Utc::now().to_rfc3339(),
                total_segments: segments.len(),
            };
            let bytes = serde_json::to_vec(&file).map_err(|e| {
                error!("Failed to serialize transcripts to JSON: {}", e);
                anyhow::anyhow!("JSON serialization failed: {}", e)
            })?;
            (bytes, segments.len())
        };

        let transcript_path = folder.join("transcripts.json");
        let temp_path = folder.join(".transcripts.json.tmp");

        // Write to temp file with error handling
        std::fs::write(&temp_path, &bytes)
            .map_err(|e| {
                error!("Failed to write transcript temp file");
                anyhow::anyhow!("Failed to write temp file: {}", e)
            })?;

        // Atomic rename
        std::fs::rename(&temp_path, &transcript_path)
            .map_err(|e| {
                error!("Failed to replace transcript file");
                anyhow::anyhow!("Failed to rename transcript file: {}", e)
            })?;

        perf_debug!("Wrote transcripts.json with {} segments", total);
        Ok(())
    }

    // in frontend/src-tauri/src/audio/recording_saver.rs
    pub fn get_stats(&self) -> (usize, u32) {
        if let Some(ref saver) = self.incremental_saver {
            if let Ok(guard) = saver.try_lock() {
                (guard.get_checkpoint_count() as usize, 48000)
            } else {
                (0, 48000)
            }
        } else {
            (0, 48000)
        }
    }

    /// Finalizes `transcripts.json` and marks `metadata.json` with a terminal status
    /// (`completed` or `error`) so a finished recording never stays stuck as `recording`.
    fn write_final_files(&self, status: &str, recording_duration: Option<f64>) -> Result<(), String> {
        if let Some(folder) = &self.meeting_folder {
            if let Err(e) = self.write_transcripts_json(folder) {
                error!("Failed to write final transcripts");
                return Err(format!("Failed to save transcripts: {}", e));
            }

            let transcript_path = folder.join("transcripts.json");
            if !transcript_path.exists() {
                error!("Transcript file was not created");
                return Err("Transcript file verification failed".to_string());
            }
            info!("Transcripts saved and verified");
        }

        if let (Some(folder), Some(mut metadata)) = (&self.meeting_folder, self.metadata.clone()) {
            metadata.status = status.to_string();
            metadata.completed_at = Some(chrono::Utc::now().to_rfc3339());
            metadata.duration_seconds = recording_duration.or_else(|| {
                if let Ok(segments) = self.transcript_segments.lock() {
                    segments.last().map(|seg| seg.audio_end_time)
                } else {
                    None
                }
            });

            if let Err(e) = self.write_metadata(folder, &metadata) {
                error!("Failed to update metadata to {}", status);
                return Err(format!("Failed to update metadata: {}", e));
            }

            info!("✅ Metadata updated to '{}' with duration: {:?}s", status, metadata.duration_seconds);
        }

        Ok(())
    }

    async fn drain_accumulation_task(&mut self) {
        if let Some(handle) = self.accumulation_task.take() {
            match tokio::time::timeout(tokio::time::Duration::from_secs(10), handle).await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => warn!("Accumulation task ended with join error: {}", e),
                Err(_) => warn!("Timed out waiting for accumulation task to drain remaining audio"),
            }
        }
    }

    /// Stop and save using incremental saving approach
    ///
    /// # Arguments
    /// * `app` - Tauri app handle for emitting events
    /// * `recording_duration` - Actual recording duration in seconds (from RecordingState)
    pub async fn stop_and_save<R: Runtime>(
        &mut self,
        app: &AppHandle<R>,
        recording_duration: Option<f64>
    ) -> Result<Option<String>, String> {
        info!("Stopping recording saver");

        // Mark stopping and wait for the accumulation task to drain every chunk sent
        // before the pipeline closed the channel.
        if let Ok(mut is_saving) = self.is_saving.lock() {
            *is_saving = false;
        }
        self.drain_accumulation_task().await;

        // Check if incremental saver exists (indicates auto_save was enabled)
        let should_save_audio = self.incremental_saver.is_some();

        if !should_save_audio {
            info!("⚠️  No audio saver initialized (auto-save was disabled) - skipping audio finalization");
            self.write_final_files("completed", recording_duration)?;
            if let Ok(mut segments) = self.transcript_segments.lock() {
                segments.clear();
            }
            info!("✅ Transcripts and metadata finalized");
            return Ok(None);
        }

        // Finalize incremental saver (merge checkpoints into final audio.mp4)
        let final_audio_path = if let Some(saver_arc) = &self.incremental_saver {
            let mut saver = saver_arc.lock().await;
            match saver.finalize().await {
                Ok(path) => {
                    info!("Successfully finalized audio");
                    path
                }
                Err(e) => {
                    error!("Failed to finalize incremental saver");
                    let _ = self.write_final_files("error", recording_duration);
                    return Err(format!("Failed to finalize audio: {}", e));
                }
            }
        } else {
            error!("No incremental saver initialized - cannot save recording");
            let _ = self.write_final_files("error", recording_duration);
            return Err("No incremental saver initialized".to_string());
        };

        self.write_final_files("completed", recording_duration)?;

        // Emit save event with audio and transcript paths
        let save_event = serde_json::json!({
            "audio_file": final_audio_path.to_string_lossy(),
            "transcript_file": self.meeting_folder.as_ref()
                .map(|f| f.join("transcripts.json").to_string_lossy().to_string()),
            "meeting_name": self.meeting_name,
            "meeting_folder": self.meeting_folder.as_ref()
                .map(|f| f.to_string_lossy().to_string())
        });

        if let Err(e) = app.emit("recording-saved", &save_event) {
            warn!("Failed to emit recording-saved event: {}", e);
        }

        // Clean up transcript segments
        if let Ok(mut segments) = self.transcript_segments.lock() {
            segments.clear();
        }

        Ok(Some(final_audio_path.to_string_lossy().to_string()))
    }

    /// Get the meeting folder path (for passing to backend)
    pub fn get_meeting_folder(&self) -> Option<&PathBuf> {
        self.meeting_folder.as_ref()
    }

    /// Get accumulated transcript segments (for reload sync)
    pub fn get_transcript_segments(&self) -> Vec<TranscriptSegment> {
        if let Ok(segments) = self.transcript_segments.lock() {
            segments.clone()
        } else {
            Vec::new()
        }
    }

    /// Get meeting name (for reload sync)
    pub fn get_meeting_name(&self) -> Option<String> {
        self.meeting_name.clone()
    }
}

impl Default for RecordingSaver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::recording_state::DeviceType;
    use tempfile::tempdir;

    fn test_metadata(status: &str) -> MeetingMetadata {
        MeetingMetadata {
            version: "1.0".to_string(),
            meeting_id: None,
            meeting_name: Some("Test".to_string()),
            created_at: chrono::Utc::now().to_rfc3339(),
            completed_at: None,
            duration_seconds: None,
            devices: DeviceInfo { microphone: None, system_audio: None },
            audio_file: "audio.mp4".to_string(),
            transcript_file: "transcripts.json".to_string(),
            sample_rate: 48000,
            status: status.to_string(),
        }
    }

    #[tokio::test]
    async fn drain_accumulation_keeps_every_queued_chunk_even_after_stopping_flag() {
        let dir = tempdir().unwrap();
        let meeting_folder = dir.path().join("Drain_Test");
        std::fs::create_dir_all(meeting_folder.join(".checkpoints")).unwrap();

        let mut saver = RecordingSaver::new();
        saver.meeting_folder = Some(meeting_folder.clone());
        saver.metadata = Some(test_metadata("recording"));
        saver.incremental_saver = Some(Arc::new(AsyncMutex::new(
            IncrementalAudioSaver::new(meeting_folder.clone(), 48000).unwrap(),
        )));

        let (tx, rx) = mpsc::unbounded_channel();
        saver.start_accumulation(true, rx);
        // Simulate sending final flushed chunks immediately before closing & stopping.
        for i in 0..4 {
            tx.send(AudioChunk {
                data: vec![0.25; 12_000],
                sample_rate: 48000,
                timestamp: i as f64 * 0.25,
                chunk_id: i,
                device_type: DeviceType::Microphone,
            })
            .unwrap();
        }
        *saver.is_saving.lock().unwrap() = false;
        drop(tx);

        saver.drain_accumulation_task().await;
        let audio_path = saver
            .incremental_saver
            .as_ref()
            .unwrap()
            .lock()
            .await
            .finalize()
            .await
            .unwrap();
        assert!(audio_path.exists());
    }

    #[test]
    fn write_final_files_marks_metadata_completed_or_error_and_writes_transcripts() {
        let dir = tempdir().unwrap();
        let meeting_folder = dir.path().join("Meta_Test");
        std::fs::create_dir_all(&meeting_folder).unwrap();

        let mut saver = RecordingSaver::new();
        saver.meeting_folder = Some(meeting_folder.clone());
        saver.metadata = Some(test_metadata("recording"));
        saver.add_transcript_chunk("Olá".to_string());

        saver.write_final_files("completed", Some(12.5)).unwrap();
        let meta: MeetingMetadata = serde_json::from_str(
            &std::fs::read_to_string(meeting_folder.join("metadata.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(meta.status, "completed");
        assert!(meta.completed_at.is_some());
        assert_eq!(meta.duration_seconds, Some(12.5));
        assert!(meeting_folder.join("transcripts.json").exists());

        saver.write_final_files("error", None).unwrap();
        let meta: MeetingMetadata = serde_json::from_str(
            &std::fs::read_to_string(meeting_folder.join("metadata.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(meta.status, "error");
    }

    #[test]
    fn unavailable_base_folder_still_initializes_saver_in_default_folder() {
        let temp = tempfile::tempdir().unwrap();
        let blocked = temp.path().join("blocked-path");
        std::fs::write(&blocked, b"file").unwrap();
        let default_dir = temp.path().join("default-recordings");

        let mut saver = RecordingSaver::new();
        saver.set_base_folder(blocked);
        saver
            .initialize_meeting_folder_with_default("Test Fallback", true, &default_dir)
            .expect("saver should fall back to default folder");

        let folder = saver.get_meeting_folder().expect("meeting_folder set");
        assert!(folder.starts_with(&default_dir));
        assert!(saver.incremental_saver.is_some());
        assert!(folder.join("metadata.json").is_file());
    }
}
