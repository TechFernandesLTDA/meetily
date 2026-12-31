use std::io::Write;
use std::path::{Path, PathBuf};
use anyhow::{Result, anyhow};
use log::{info, warn, error};
use super::encode::{encode_adts_audio, encode_single_audio};
use super::recording_state::AudioChunk;
use serde::{Serialize, Deserialize};

use super::ffmpeg::find_ffmpeg_path;

/// Samples in one AAC frame
const AAC_FRAME: usize = 1024;
/// Frames of the previous checkpoint repeated at the start of each `.aac` copy.
/// The joined file drops them, so the encoder is already settled at the seam.
const LEAD_FRAMES: usize = 4;

/// Audio data without device type (we only store mixed audio)
#[derive(Clone)]
struct AudioData {
    data: Vec<f32>,
    // sample_rate: u32,
}

/// Incremental audio saver that writes checkpoints every 30 seconds
/// to minimize memory usage and enable crash recovery
pub struct IncrementalAudioSaver {
    checkpoint_buffer: Vec<AudioData>,
    /// Samples held in `checkpoint_buffer`, kept as a running count so a new
    /// chunk does not re-sum the whole 30 s buffer.
    buffered_samples: usize,
    checkpoint_interval_samples: usize,  // 30s at 48kHz = 1,440,000 samples
    checkpoint_count: u32,
    /// End of the previous checkpoint, see `LEAD_FRAMES`
    lead: Vec<f32>,
    checkpoints_dir: PathBuf,
    meeting_folder: PathBuf,
    sample_rate: u32,
}

impl IncrementalAudioSaver {
    /// Create a new incremental saver
    ///
    /// # Arguments
    /// * `meeting_folder` - Path to the meeting folder (contains .checkpoints/)
    /// * `sample_rate` - Sample rate of audio (typically 48000)
    pub fn new(meeting_folder: PathBuf, sample_rate: u32) -> Result<Self> {
        let checkpoints_dir = meeting_folder.join(".checkpoints");

        // Verify checkpoints directory exists
        if !checkpoints_dir.exists() {
            return Err(anyhow!("Checkpoints directory does not exist: {}", checkpoints_dir.display()));
        }

        Ok(Self {
            checkpoint_buffer: Vec::new(),
            buffered_samples: 0,
            checkpoint_interval_samples: sample_rate as usize * 30, // 30 seconds
            checkpoint_count: 0,
            lead: Vec::new(),
            checkpoints_dir,
            meeting_folder,
            sample_rate,
        })
    }

    /// Add an audio chunk to the buffer
    /// Automatically saves a checkpoint when buffer reaches 30 seconds
    pub fn add_chunk(&mut self, chunk: AudioChunk) -> Result<()> {
        let audio_data = AudioData {
            data: chunk.data,
            // sample_rate: chunk.sample_rate,
        };

        self.buffered_samples += audio_data.data.len();
        self.checkpoint_buffer.push(audio_data);

        // Save checkpoint when buffer reaches threshold (30 seconds)
        if self.buffered_samples >= self.checkpoint_interval_samples {
            self.save_checkpoint(false)?;
        }

        Ok(())
    }

    /// Save current buffer as a checkpoint file. Unless it is the last one, only
    /// whole AAC frames are written and the rest stays for the next checkpoint:
    /// a partial frame would be padded with silence inside the recording.
    fn save_checkpoint(&mut self, last: bool) -> Result<()> {
        // Concatenate all chunks in buffer
        let mut audio_data: Vec<f32> = Vec::with_capacity(self.buffered_samples);
        for chunk in &self.checkpoint_buffer {
            audio_data.extend_from_slice(&chunk.data);
        }

        if audio_data.is_empty() {
            warn!("Attempted to save empty checkpoint, skipping");
            return Ok(());
        }

        let rest = if last {
            Vec::new()
        } else {
            audio_data.split_off(audio_data.len() - audio_data.len() % AAC_FRAME)
        };

        // Generate checkpoint filename
        let checkpoint_path = self.checkpoints_dir
            .join(format!("audio_chunk_{:03}.mp4", self.checkpoint_count));

        // Encode and save checkpoint
        encode_single_audio(
            bytemuck::cast_slice(&audio_data),
            self.sample_rate,
            1,  // mono
            &checkpoint_path
        )?;

        // Frame-joinable copy. Without it the merge falls back to plain concat.
        let mut with_lead = std::mem::take(&mut self.lead);
        with_lead.extend_from_slice(&audio_data);
        if write_joinable_copy(&with_lead, self.sample_rate, &checkpoint_path.with_extension("aac")).is_err() {
            warn!("Failed to write the joinable copy of a checkpoint");
        }
        self.lead = audio_data[audio_data.len().saturating_sub(LEAD_FRAMES * AAC_FRAME)..].to_vec();

        self.buffered_samples = rest.len();
        self.checkpoint_buffer.clear();
        if !rest.is_empty() {
            self.checkpoint_buffer.push(AudioData { data: rest });
        }

        let duration_seconds = audio_data.len() as f32 / self.sample_rate as f32;
        self.checkpoint_count += 1;

        info!("Saved checkpoint {}: {:.2}s of audio ({} samples)",
              self.checkpoint_count,
              duration_seconds,
              audio_data.len());

        Ok(())
    }

    /// Finalize the recording: save final checkpoint, merge all checkpoints, cleanup
    ///
    /// Returns the path to the final merged audio.mp4 file
    pub async fn finalize(&mut self) -> Result<PathBuf> {
        info!("Finalizing incremental recording...");

        // Save final buffer if not empty
        if !self.checkpoint_buffer.is_empty() {
            info!("Saving final checkpoint with remaining {} chunks", self.checkpoint_buffer.len());
            self.save_checkpoint(true)?;
        }

        if self.checkpoint_count == 0 {
            return Err(anyhow!("No audio checkpoints to merge - recording may have failed"));
        }

        // Merge all checkpoints using FFmpeg concat
        let final_audio_path = self.meeting_folder.join("audio.mp4");
        self.merge_checkpoints(&final_audio_path).await?;

        // Clean up checkpoints directory
        info!("Cleaning up {} checkpoint files", self.checkpoint_count);
        if std::fs::remove_dir_all(&self.checkpoints_dir).is_err() {
            warn!("Failed to clean up checkpoints");
            // Non-fatal - user can manually delete
        }

        info!("Finalized recording");

        Ok(final_audio_path)
    }

    /// Merge all checkpoint files into final audio.mp4
    async fn merge_checkpoints(&self, output: &PathBuf) -> Result<()> {
        info!("Merging {} checkpoints into final audio file...", self.checkpoint_count);

        let mut checkpoints = Vec::with_capacity(self.checkpoint_count as usize);
        for i in 0..self.checkpoint_count {
            let checkpoint_path = self.checkpoints_dir
                .join(format!("audio_chunk_{:03}.mp4", i));

            // Verify checkpoint exists
            if !checkpoint_path.exists() {
                return Err(anyhow!("Checkpoint file missing: {}", checkpoint_path.display()));
            }
            checkpoints.push(checkpoint_path);
        }

        merge_audio(&checkpoints, &self.checkpoints_dir, output)?;

        // Verify output file was created
        if !output.exists() {
            return Err(anyhow!("Merged audio file was not created: {}", output.display()));
        }

        info!("Successfully merged {} checkpoints", self.checkpoint_count);

        Ok(())
    }

    /// Get the meeting folder path
    pub fn get_meeting_folder(&self) -> &PathBuf {
        &self.meeting_folder
    }

    /// Get current checkpoint count
    pub fn get_checkpoint_count(&self) -> u32 {
        self.checkpoint_count
    }
}

/// Writes the `.aac` copy of a checkpoint. It only takes its final name when it
/// holds every frame: if the app dies half way, FFmpeg still closes a shorter but
/// valid file, and joining it would silently drop the end of that checkpoint.
fn write_joinable_copy(samples: &[f32], sample_rate: u32, path: &Path) -> Result<()> {
    let partial = path.with_extension("aac.tmp");
    let result = encode_adts_audio(bytemuck::cast_slice(samples), sample_rate, 1, &partial).and_then(|_| {
        // One frame per 1024 samples, rounded up, plus the encoder's flush frame
        let expected = samples.len().div_ceil(AAC_FRAME) + 1;
        let found = adts_frames(&std::fs::read(&partial)?)?.len();
        if found != expected {
            return Err(anyhow!("AAC copy has {} frames, expected {}", found, expected));
        }
        Ok(std::fs::rename(&partial, path)?)
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    result
}

/// Position of a checkpoint in the recording: names stop sorting after `999`.
fn checkpoint_index(path: &Path) -> u32 {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| stem.rsplit('_').next())
        .and_then(|number| number.parse().ok())
        .unwrap_or(u32::MAX)
}

/// Joins the checkpoints into `output` without re-encoding. Plain concat of the
/// `.mp4` files leaves a short silence at every seam (encoder priming and padding),
/// so the `.aac` copies are joined frame by frame; concat remains the fallback for
/// recordings that do not have them.
fn merge_audio(checkpoints: &[PathBuf], checkpoints_dir: &Path, output: &Path) -> Result<()> {
    let joinable: Vec<PathBuf> = checkpoints.iter().map(|path| path.with_extension("aac")).collect();
    if joinable.iter().all(|path| path.exists()) {
        let joined = checkpoints_dir.join("joined.aac");
        let result = join_adts(&joinable, &joined).and_then(|_| {
            run_ffmpeg(&[], &joined, &["-c", "copy", "-movflags", "+faststart"], output)
        });
        let _ = std::fs::remove_file(&joined);
        match result {
            Ok(()) => return Ok(()),
            Err(_) => warn!("Seamless merge failed, using concat"),
        }
    }

    // Create concat list file for FFmpeg
    let list_file = checkpoints_dir.join("concat_list.txt");
    let mut list_content = String::new();
    for checkpoint_path in checkpoints {
        // Use absolute path for FFmpeg (required for safe mode)
        let abs_path = checkpoint_path.canonicalize()?;
        list_content.push_str(&format!("file '{}'\n", abs_path.display()));
    }
    std::fs::write(&list_file, list_content)?;

    let result = run_ffmpeg(&["-f", "concat", "-safe", "0"], &list_file, &["-c", "copy"], output);
    let _ = std::fs::remove_file(&list_file);
    result
}

fn run_ffmpeg(input_args: &[&str], input: &Path, output_args: &[&str], output: &Path) -> Result<()> {
    let ffmpeg_path = find_ffmpeg_path()
        .ok_or_else(|| anyhow!("FFmpeg not found. Please install FFmpeg to finalize recordings."))?;

    let mut command = std::process::Command::new(ffmpeg_path);
    command
        .args(input_args)
        .arg("-i")
        .arg(input)
        .args(output_args)
        .arg("-y")
        .arg(output);

    // Hide console window on Windows to prevent CMD popup during finalization
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let result = command.output()?;
    if !result.status.success() {
        let stderr = String::from_utf8_lossy(&result.stderr);
        error!("FFmpeg merge failed");
        return Err(anyhow!("FFmpeg concat failed: {}", stderr));
    }
    Ok(())
}

/// Splits an ADTS stream into its frames (header included).
fn adts_frames(mut data: &[u8]) -> Result<Vec<&[u8]>> {
    let mut frames = Vec::new();
    while !data.is_empty() {
        if data.len() < 7 || data[0] != 0xFF || data[1] & 0xF0 != 0xF0 {
            return Err(anyhow!("Invalid AAC frame header"));
        }
        let length = ((data[3] as usize & 0x03) << 11) | ((data[4] as usize) << 3) | (data[5] as usize >> 5);
        if length < 7 || length > data.len() {
            return Err(anyhow!("Invalid AAC frame length"));
        }
        let (frame, rest) = data.split_at(length);
        frames.push(frame);
        data = rest;
    }
    Ok(frames)
}

/// Each part but the first starts with `LEAD_FRAMES` repeated frames, and each but
/// the last ends with the encoder's flush frame. Both are dropped.
fn join_adts(parts: &[PathBuf], output: &Path) -> Result<()> {
    let mut file = std::io::BufWriter::new(std::fs::File::create(output)?);
    for (index, part) in parts.iter().enumerate() {
        let data = std::fs::read(part)?;
        let frames = adts_frames(&data)?;
        let from = if index == 0 { 0 } else { LEAD_FRAMES };
        let to = if index + 1 == parts.len() { frames.len() } else { frames.len().saturating_sub(1) };
        if from >= to {
            return Err(anyhow!("AAC checkpoint is too short"));
        }
        for frame in &frames[from..to] {
            file.write_all(frame)?;
        }
    }
    file.flush()?;
    Ok(())
}

/// Audio recovery status for transcript recovery feature
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioRecoveryStatus {
    pub status: String, // "success" | "partial" | "failed" | "none"
    pub chunk_count: u32,
    pub estimated_duration_seconds: f64,
    pub audio_file_path: Option<String>,
    pub message: String,
}

/// Recover audio from checkpoint files
/// This is called by the transcript recovery system to merge audio chunks after a crash
#[tauri::command]
pub async fn recover_audio_from_checkpoints(
    meeting_folder: String,
    _sample_rate: u32
) -> Result<AudioRecoveryStatus, String> {
    info!("Starting audio recovery");

    let folder_path = PathBuf::from(&meeting_folder);
    let checkpoints_dir = folder_path.join(".checkpoints");

    // Check if checkpoints directory exists
    if !checkpoints_dir.exists() {
        info!("No checkpoints directory found");
        return Ok(AudioRecoveryStatus {
            status: "none".to_string(),
            chunk_count: 0,
            estimated_duration_seconds: 0.0,
            audio_file_path: None,
            message: "No audio checkpoints found".to_string(),
        });
    }

    // Scan for checkpoint files
    let mut checkpoint_files: Vec<_> = std::fs::read_dir(&checkpoints_dir)
        .map_err(|e| format!("Failed to read checkpoints directory: {}", e))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry.path().extension().and_then(|s| s.to_str()) == Some("mp4")
        })
        .collect();

    if checkpoint_files.is_empty() {
        info!("No checkpoint files found");
        return Ok(AudioRecoveryStatus {
            status: "none".to_string(),
            chunk_count: 0,
            estimated_duration_seconds: 0.0,
            audio_file_path: None,
            message: "No audio checkpoint files found".to_string(),
        });
    }

    // Sort by filename (audio_chunk_000.mp4, audio_chunk_001.mp4, etc.)
    checkpoint_files.sort_by_key(|entry| checkpoint_index(&entry.path()));

    let chunk_count = checkpoint_files.len() as u32;
    let estimated_duration = (chunk_count as f64) * 30.0; // 30 seconds per chunk

    info!("Found {} checkpoint files, estimated duration: {:.2}s", chunk_count, estimated_duration);

    let output_path = folder_path.join("audio.mp4");
    let output_path_str = output_path.to_str()
        .ok_or("Invalid output path")?
        .to_string();

    let checkpoints: Vec<PathBuf> = checkpoint_files.iter().map(|entry| entry.path()).collect();

    match merge_audio(&checkpoints, &checkpoints_dir, &output_path) {
        Ok(()) => {
            info!("Successfully recovered audio from {} checkpoints", chunk_count);

            Ok(AudioRecoveryStatus {
                status: "success".to_string(),
                chunk_count,
                estimated_duration_seconds: estimated_duration,
                audio_file_path: Some(output_path_str),
                message: format!("Successfully recovered {} audio chunks", chunk_count),
            })
        }
        Err(e) => {
            error!("Audio recovery failed");
            Ok(AudioRecoveryStatus {
                status: "failed".to_string(),
                chunk_count,
                estimated_duration_seconds: estimated_duration,
                audio_file_path: None,
                message: format!("FFmpeg failed: {}", e),
            })
        }
    }
}

/// Clean up checkpoint files after successful recording or recovery
/// This command is called by the frontend after successful save to clean up checkpoint files
#[tauri::command]
pub async fn cleanup_checkpoints(meeting_folder: String) -> Result<(), String> {
    info!("Cleaning up checkpoints");

    let folder_path = PathBuf::from(&meeting_folder);
    let checkpoints_dir = folder_path.join(".checkpoints");

    if checkpoints_dir.exists() {
        std::fs::remove_dir_all(&checkpoints_dir)
            .map_err(|e| format!("Failed to remove checkpoints directory: {}", e))?;
        info!("Successfully cleaned up checkpoints directory");
    } else {
        info!("No checkpoints directory to clean up");
    }

    Ok(())
}

/// Check if a meeting folder has audio checkpoint files
/// Returns true if .checkpoints/ directory exists and contains .mp4 files
#[tauri::command]
pub async fn has_audio_checkpoints(meeting_folder: String) -> Result<bool, String> {
    let folder_path = PathBuf::from(&meeting_folder);
    let checkpoints_dir = folder_path.join(".checkpoints");

    // Check if checkpoints directory exists
    if !checkpoints_dir.exists() {
        return Ok(false);
    }

    // Scan for .mp4 checkpoint files
    let has_mp4_files = std::fs::read_dir(&checkpoints_dir)
        .map_err(|e| format!("Failed to read checkpoints directory: {}", e))?
        .filter_map(|entry| entry.ok())
        .any(|entry| {
            entry.path().extension().and_then(|s| s.to_str()) == Some("mp4")
        });

    Ok(has_mp4_files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use super::super::recording_state::DeviceType;

    #[tokio::test]
    async fn test_checkpoint_creation() {
        // Create temp meeting folder
        let temp_dir = tempdir().unwrap();
        let meeting_folder = temp_dir.path().join("Test_Meeting");
        std::fs::create_dir_all(&meeting_folder).unwrap();
        std::fs::create_dir_all(meeting_folder.join(".checkpoints")).unwrap();

        let mut saver = IncrementalAudioSaver::new(
            meeting_folder.clone(),
            48000
        ).unwrap();

        // Add 60 seconds worth of audio (should create 2 checkpoints)
        for i in 0..120 {  // 120 chunks of 0.5s each
            let chunk = AudioChunk {
                data: vec![0.5f32; 24000],  // 0.5s at 48kHz
                sample_rate: 48000,
                timestamp: i as f64 * 0.5,  // timestamp in seconds
                chunk_id: i as u64,
                device_type: DeviceType::Microphone,
            };
            saver.add_chunk(chunk).unwrap();
        }

        // Verify 2 checkpoints created
        assert_eq!(saver.checkpoint_count, 2);

        // Finalize and verify merge
        let final_path = saver.finalize().await.unwrap();
        assert!(final_path.exists());

        // Verify checkpoints directory deleted
        assert!(!meeting_folder.join(".checkpoints").exists());
    }

    fn decode(path: &Path) -> Vec<f32> {
        let output = std::process::Command::new(find_ffmpeg_path().unwrap())
            .args(["-v", "error", "-i"])
            .arg(path)
            .args(["-f", "f32le", "-ac", "1", "-"])
            .output()
            .unwrap();
        output.stdout.chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect()
    }

    #[tokio::test]
    async fn merged_audio_keeps_its_length_across_checkpoints() {
        let temp_dir = tempdir().unwrap();
        let meeting_folder = temp_dir.path().join("Seamless");
        std::fs::create_dir_all(meeting_folder.join(".checkpoints")).unwrap();
        let mut saver = IncrementalAudioSaver::new(meeting_folder.clone(), 48000).unwrap();

        let tone = |i: usize| 0.4 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48000.0).sin();
        // Three full checkpoints and a tail, in chunks that do not align to AAC frames
        let total = 95 * 48000 + 357;
        for start in (0..total).step_by(24000) {
            saver.add_chunk(AudioChunk {
                data: (start..total.min(start + 24000)).map(tone).collect(),
                sample_rate: 48000,
                timestamp: start as f64 / 48000.0,
                chunk_id: (start / 24000) as u64,
                device_type: DeviceType::Microphone,
            }).unwrap();
        }
        let audio = decode(&saver.finalize().await.unwrap());

        // Only the encoder's priming at the start and the last frame's padding are extra
        assert!(audio.len() >= total + AAC_FRAME && audio.len() < total + 2 * AAC_FRAME,
                "decoded {} samples for {}", audio.len(), total);
        let worst = (0..total - AAC_FRAME)
            .map(|i| (audio[AAC_FRAME + i] - tone(i)).abs())
            .fold(0.0f32, f32::max);
        assert!(worst < 0.05, "seam error {}", worst);
    }

    #[tokio::test]
    async fn missing_joinable_copy_keeps_all_the_audio() {
        let temp_dir = tempdir().unwrap();
        let meeting_folder = temp_dir.path().join("Fallback");
        std::fs::create_dir_all(meeting_folder.join(".checkpoints")).unwrap();
        let mut saver = IncrementalAudioSaver::new(meeting_folder.clone(), 48000).unwrap();
        let total = 65 * 48000;
        for i in 0..130 {
            saver.add_chunk(AudioChunk {
                data: vec![0.1; 24000],
                sample_rate: 48000,
                timestamp: i as f64 * 0.5,
                chunk_id: i,
                device_type: DeviceType::Microphone,
            }).unwrap();
        }
        std::fs::remove_file(meeting_folder.join(".checkpoints/audio_chunk_001.aac")).unwrap();

        let audio = decode(&saver.finalize().await.unwrap());

        assert!(audio.len() >= total, "decoded {} samples for {}", audio.len(), total);
    }

    #[test]
    fn checkpoints_sort_by_number() {
        assert!(checkpoint_index(Path::new("audio_chunk_999.mp4")) < checkpoint_index(Path::new("audio_chunk_1000.mp4")));
    }

    #[test]
    fn truncated_adts_is_rejected() {
        assert!(adts_frames(&[0xFF, 0xF1, 0x4C, 0x40, 0x7F, 0xFF, 0xFC]).is_err());
        assert!(adts_frames(b"not audio").is_err());
    }

    #[tokio::test]
    async fn test_empty_recording() {
        let temp_dir = tempdir().unwrap();
        let meeting_folder = temp_dir.path().join("Empty_Test");
        std::fs::create_dir_all(&meeting_folder).unwrap();
        std::fs::create_dir_all(meeting_folder.join(".checkpoints")).unwrap();

        let mut saver = IncrementalAudioSaver::new(
            meeting_folder.clone(),
            48000
        ).unwrap();

        // Try to finalize without adding any chunks
        let result = saver.finalize().await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("No audio checkpoints"));
    }
}
