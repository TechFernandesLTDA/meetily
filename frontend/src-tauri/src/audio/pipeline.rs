#[cfg(target_os = "linux")]
use crate::sync_ext::LockExt;
use std::sync::Arc;
use std::collections::VecDeque;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use anyhow::Result;
use log::{debug, error, info, warn};
use rubato::{Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction};

use super::devices::AudioDevice;
use super::recording_state::{AudioChunk, AudioError, RecordingState, DeviceType};
use super::audio_processing::{audio_to_mono, LoudnessNormalizer, NoiseSuppressionProcessor, HighPassFilter};
use super::vad::{ContinuousVadProcessor};

/// How long a silence must last before the VAD closes a speech segment, and
/// therefore how long the audio clips handed to the ASR engine are.
///
/// Live-path policy: 500ms (matches the established Meetily Pro live policy).
/// The batch paths (`import.rs` / `retranscription.rs`) use 2000ms instead —
/// they have no latency requirement, so they optimize purely for ASR request
/// length. The live path cannot: with continuous audio (e.g. a podcast played
/// as system audio) a 2000ms redemption keeps one VAD segment open
/// indefinitely, withholds live transcript emission, and overruns the
/// accumulated-speech-buffer warning threshold. Bounded live segmentation
/// during continuous speech is tracked separately in #756.
const VAD_REDEMPTION_TIME_MS: u32 = 500;

#[cfg(all(test, target_os = "linux"))]
mod linux_mixing_tests {
    use super::*;

    #[test]
    fn unequal_delivery_boundaries_do_not_expand_the_timeline() {
        let mut ring = AudioMixerRingBuffer::new(48000);
        let mut positions = [0u64; 2];
        let mut output = [Vec::new(), Vec::new()];
        for _ in 0..6 {
            for (role, index, count) in [(DeviceType::Microphone, 0, 16384), (DeviceType::System, 1, 8192), (DeviceType::System, 1, 8192)] {
                let samples = (positions[index]..positions[index] + count).map(|n| n as f32).collect();
                ring.add_samples_at(role, samples, positions[index]);
                positions[index] += count;
                while let Some((mic, system)) = ring.extract_aligned(false) {
                    output[0].extend(mic); output[1].extend(system);
                }
            }
        }
        while let Some((mic, system)) = ring.extract_aligned(true) {
            output[0].extend(mic); output[1].extend(system);
        }
        let expected: Vec<_> = (0..98304).map(|n| n as f32).collect();
        assert_eq!(output[0], expected);
        assert_eq!(output[1], expected);
    }

    #[test]
    fn counterpart_within_lead_is_kept_and_beyond_lead_is_padded_once() {
        let mut ring = AudioMixerRingBuffer::new(48000);
        // Mic leads by 330 ms, the delivery spread measured between PipeWire sources.
        ring.add_samples_at(DeviceType::Microphone, vec![1.0; 28800 + 15840], 0);
        assert!(ring.extract_aligned(false).is_none());
        ring.add_samples_at(DeviceType::System, vec![3.0; 28800], 0);
        let (mic, system) = ring.extract_aligned(false).unwrap();
        assert_eq!(mic, vec![1.0; 28800]);
        assert_eq!(system, vec![3.0; 28800]);
        // A silent counterpart is padded only once the leader is a full second past the window.
        ring.add_samples_at(DeviceType::Microphone, vec![2.0; 105599 - 44640], 44640);
        assert!(ring.extract_aligned(false).is_none());
        ring.add_samples_at(DeviceType::Microphone, vec![2.0], 105599);
        let (mic, system) = ring.extract_aligned(false).unwrap();
        assert_eq!(&mic[..15840], &[1.0; 15840]);
        assert_eq!(system, vec![0.0; 28800]);
        // Its late arrival is not replayed into later windows.
        ring.add_samples_at(DeviceType::System, vec![3.0; 28800], 28800);
        while let Some((_, system)) = ring.extract_aligned(true) {
            assert!(system.iter().all(|&sample| sample == 0.0));
        }
    }

    #[test]
    fn earlier_counterpart_is_retained_before_the_first_window_is_emitted() {
        let mut ring = AudioMixerRingBuffer::new(48000);
        ring.add_samples_at(DeviceType::System, vec![2.0; 3], 2);
        ring.add_samples_at(DeviceType::Microphone, vec![1.0; 5], 0);
        let (mic, system) = ring.extract_aligned(true).unwrap();
        assert_eq!(mic, vec![1.0; 5]);
        assert_eq!(system, vec![0.0, 0.0, 2.0, 2.0, 2.0]);
    }

    #[test]
    fn single_role_flush_preserves_exact_partial_window_and_gaps() {
        let mut ring = AudioMixerRingBuffer::new(48000);
        ring.add_samples_at(DeviceType::System, vec![1.0; 3], 10);
        ring.add_samples_at(DeviceType::System, vec![2.0; 2], 15);
        let (mic, system) = ring.extract_aligned(true).unwrap();
        assert_eq!(mic, vec![0.0; 7]);
        assert_eq!(system, vec![1.0, 1.0, 1.0, 0.0, 0.0, 2.0, 2.0]);
    }

    #[test]
    fn recovery_gap_preserves_the_tail_and_every_recovered_sample() {
        for role in [DeviceType::Microphone, DeviceType::System] {
            for gap in [230401, 6 * 48000] {
                let mut ring = AudioMixerRingBuffer::new(48000);
                ring.add_samples_at(role.clone(), vec![1.0; 28811], 0);
                ring.extract_aligned(true).unwrap();
                ring.add_samples_at(role.clone(), vec![0.75; 960], 28811 + gap);
                let mut output = Vec::new();
                while let Some((mic, system)) = ring.extract_aligned(true) {
                    output.extend(if role == DeviceType::Microphone { mic } else { system });
                }
                let mut expected = vec![1.0; 11];
                expected.resize(11 + gap as usize, 0.0);
                expected.extend(vec![0.75; 960]);
                assert_eq!(output.len(), expected.len());
                assert_eq!(output, expected);
                assert_eq!(ring.take_dropped_samples(), (0, 0));
            }
        }
    }

    #[test]
    fn overlapping_packets_keep_first_arrival_and_partial_tails() {
        let mut ring = AudioMixerRingBuffer::new(48000);
        ring.window_size_samples = 4;
        ring.add_samples_at(DeviceType::Microphone, vec![1.0, 2.0, 3.0, 4.0, 5.0], 10);
        ring.add_samples_at(DeviceType::Microphone, vec![9.0, 9.0, 6.0, 7.0], 13);
        let (first, _) = ring.extract_aligned(true).unwrap();
        let (tail, _) = ring.extract_aligned(true).unwrap();
        assert_eq!(first, vec![1.0, 2.0, 3.0, 4.0]);
        assert_eq!(tail, vec![5.0, 6.0, 7.0]);
        assert!(ring.extract_aligned(true).is_none());
    }

    #[test]
    fn capacity_counts_real_samples_and_drops_only_the_newest_overflow() {
        let mut ring = AudioMixerRingBuffer::new(48000);
        ring.window_size_samples = 4;
        ring.max_buffer_size = 8;
        ring.add_samples_at(DeviceType::Microphone, vec![1.0; 3], 0);
        ring.add_samples_at(DeviceType::Microphone, vec![2.0; 6], 100);
        assert_eq!(ring.take_dropped_samples(), (1, 0));
        let mut output = Vec::new();
        while let Some((mic, _)) = ring.extract_aligned(true) {
            output.extend(mic);
        }
        assert_eq!(output.len(), 105);
        assert_eq!(&output[..3], &[1.0; 3]);
        assert!(output[3..100].iter().all(|&sample| sample == 0.0));
        assert_eq!(&output[100..], &[2.0; 5]);
    }
}

#[cfg(not(target_os = "linux"))]
#[derive(Debug, Clone, Copy)]
struct PendingGap {
    /// Index in the role's buffer immediately before the first post-gap chunk.
    offset: usize,
    /// Smallest gap observed since this candidate opened (drops to <= tolerance on burst catch-up).
    min_gap: u64,
    /// Timestamp (in samples from origin) of the first chunk that exposed the gap.
    first_end: u64,
    /// Latest chunk timestamp (in samples from origin) seen while confirming the gap.
    last_end: u64,
}

/// Ring buffer for synchronized audio mixing
/// Accumulates samples from mic and system streams until we have aligned windows
struct AudioMixerRingBuffer {
    #[cfg(not(target_os = "linux"))]
    mic_buffer: VecDeque<f32>,
    #[cfg(not(target_os = "linux"))]
    system_buffer: VecDeque<f32>,
    #[cfg(not(target_os = "linux"))]
    mic_seen: bool,
    #[cfg(not(target_os = "linux"))]
    system_seen: bool,
    #[cfg(not(target_os = "linux"))]
    mic_paused: bool,
    #[cfg(not(target_os = "linux"))]
    system_paused: bool,
    #[cfg(not(target_os = "linux"))]
    max_stream_lead_samples: usize,
    #[cfg(not(target_os = "linux"))]
    sample_rate: u32,
    #[cfg(not(target_os = "linux"))]
    gap_tolerance_samples: u64,
    #[cfg(not(target_os = "linux"))]
    gap_confirm_samples: u64,
    #[cfg(not(target_os = "linux"))]
    timeline_origin_samples: Option<u64>,
    #[cfg(not(target_os = "linux"))]
    common_stall_shift_samples: u64,
    #[cfg(not(target_os = "linux"))]
    emitted_samples: u64,
    #[cfg(not(target_os = "linux"))]
    mic_pending_gap: Option<PendingGap>,
    #[cfg(not(target_os = "linux"))]
    system_pending_gap: Option<PendingGap>,
    #[cfg(target_os = "linux")]
    mic_buffer: VecDeque<PositionedAudio>,
    #[cfg(target_os = "linux")]
    system_buffer: VecDeque<PositionedAudio>,
    window_size_samples: usize,
    max_buffer_size: usize,
    mic_dropped_samples: u64,
    system_dropped_samples: u64,
    #[cfg(target_os = "linux")]
    position: Option<u64>,
    #[cfg(target_os = "linux")]
    emitted: bool,

}

/// How far one role may run ahead before the other is padded with silence (1 s at 48 kHz).
#[cfg(target_os = "linux")]
const LINUX_MAX_STREAM_LEAD_SAMPLES: u64 = 48_000;

#[cfg(target_os = "linux")]
struct PositionedAudio {
    start: u64,
    samples: VecDeque<f32>,
}

impl AudioMixerRingBuffer {
    fn new(sample_rate: u32) -> Self {
        // Use 50ms windows for mixing
        let window_ms = 600.0;
        let window_size_samples = (sample_rate as f32 * window_ms / 1000.0) as usize;

        // CRITICAL FIX: Increase max buffer to 400ms for system audio stability
        // System audio (especially Core Audio on macOS) can have significant jitter
        // due to sample-by-sample streaming → batching → channel transmission
        // Accounts for: RNNoise buffering + Core Audio jitter + processing delays
        let max_buffer_size = window_size_samples * 8;  // 400ms (was 200ms)

        info!("🔊 Ring buffer initialized: window={}ms ({} samples), max={}ms ({} samples)",
              window_ms, window_size_samples,
              window_ms * 8.0, max_buffer_size);

        Self {
            #[cfg(not(target_os = "linux"))]
            mic_buffer: VecDeque::with_capacity(max_buffer_size),
            #[cfg(not(target_os = "linux"))]
            system_buffer: VecDeque::with_capacity(max_buffer_size),
            #[cfg(not(target_os = "linux"))]
            mic_seen: false,
            #[cfg(not(target_os = "linux"))]
            system_seen: false,
            #[cfg(not(target_os = "linux"))]
            mic_paused: false,
            #[cfg(not(target_os = "linux"))]
            system_paused: false,
            #[cfg(not(target_os = "linux"))]
            max_stream_lead_samples: sample_rate as usize,
            #[cfg(not(target_os = "linux"))]
            sample_rate,
            #[cfg(not(target_os = "linux"))]
            gap_tolerance_samples: (sample_rate / 10) as u64, // 100ms jitter allowance
            #[cfg(not(target_os = "linux"))]
            gap_confirm_samples: (sample_rate as u64 * 150) / 1000, // 150ms persistence to ignore delayed bursts
            #[cfg(not(target_os = "linux"))]
            timeline_origin_samples: None,
            #[cfg(not(target_os = "linux"))]
            common_stall_shift_samples: 0,
            #[cfg(not(target_os = "linux"))]
            emitted_samples: 0,
            #[cfg(not(target_os = "linux"))]
            mic_pending_gap: None,
            #[cfg(not(target_os = "linux"))]
            system_pending_gap: None,
            #[cfg(target_os = "linux")]
            mic_buffer: VecDeque::new(),
            #[cfg(target_os = "linux")]
            system_buffer: VecDeque::new(),
            window_size_samples,
            max_buffer_size,
            mic_dropped_samples: 0,
            system_dropped_samples: 0,
            #[cfg(target_os = "linux")]
            position: None,
            #[cfg(target_os = "linux")]
            emitted: false,
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn add_samples_at(&mut self, device_type: DeviceType, samples: Vec<f32>, timestamp_secs: f64) {
        if samples.is_empty() {
            return;
        }
        let sample_count = samples.len() as u64;
        let raw_end = (timestamp_secs.max(0.0) * self.sample_rate as f64).round() as u64;
        let raw_start = raw_end.saturating_sub(sample_count);
        let origin = *self.timeline_origin_samples.get_or_insert(raw_start);
        let mut chunk_end = raw_end.saturating_sub(origin);
        let mut chunk_start = chunk_end.saturating_sub(sample_count);

        let emitted = self.emitted_samples;
        let tolerance = self.gap_tolerance_samples;

        // If a confirmed common stall shifted the origin forward and delayed samples
        // arrive later, refund the shift once covered runs past chunk_start beyond tolerance.
        let current_covered = emitted
            + match device_type {
                DeviceType::Microphone => self.mic_buffer.len() as u64,
                DeviceType::System => self.system_buffer.len() as u64,
            };
        let behind = current_covered.saturating_sub(chunk_start);
        if self.common_stall_shift_samples > 0 && behind > tolerance {
            let refund = behind.min(self.common_stall_shift_samples);
            self.timeline_origin_samples = self
                .timeline_origin_samples
                .map(|o| o.saturating_sub(refund));
            self.common_stall_shift_samples -= refund;
            for pending in [&mut self.mic_pending_gap, &mut self.system_pending_gap] {
                if let Some(gap) = pending.as_mut() {
                    gap.min_gap = gap.min_gap.saturating_add(refund);
                    gap.first_end = gap.first_end.saturating_add(refund);
                    gap.last_end = gap.last_end.saturating_add(refund);
                }
            }
            let new_origin = self.timeline_origin_samples.unwrap_or(0);
            chunk_end = raw_end.saturating_sub(new_origin);
            chunk_start = chunk_end.saturating_sub(sample_count);
        }

        let (buffer, seen, paused, pending_gap) = match device_type {
            DeviceType::Microphone => (
                &mut self.mic_buffer,
                &mut self.mic_seen,
                &mut self.mic_paused,
                &mut self.mic_pending_gap,
            ),
            DeviceType::System => (
                &mut self.system_buffer,
                &mut self.system_seen,
                &mut self.system_paused,
                &mut self.system_pending_gap,
            ),
        };
        let covered = emitted + buffer.len() as u64;
        let gap = chunk_start.saturating_sub(covered);
        if let Some(pending) = pending_gap.as_mut() {
            // Delayed delivery arrives as a burst: covered catches up and min_gap drops
            // to <= tolerance, cancelling the candidate gap without inserting silence.
            pending.min_gap = pending.min_gap.min(gap);
            pending.last_end = pending.last_end.max(chunk_end);
            if pending.min_gap <= tolerance {
                *pending_gap = None;
            }
        } else if gap > tolerance {
            *pending_gap = Some(PendingGap {
                offset: buffer.len(),
                min_gap: gap,
                first_end: chunk_end,
                last_end: chunk_end,
            });
        }
        *paused = false;
        *seen = true;
        buffer.extend(samples);

        self.absorb_common_stall();
        self.confirm_pending_gap(DeviceType::Microphone);
        self.confirm_pending_gap(DeviceType::System);
        self.trim_overflow();
    }

    #[cfg(not(target_os = "linux"))]
    fn confirm_pending_gap(&mut self, device_type: DeviceType) {
        let other_has_pending = match device_type {
            DeviceType::Microphone => self.system_pending_gap.is_some(),
            DeviceType::System => self.mic_pending_gap.is_some(),
        };
        if other_has_pending {
            // Wait until both streams confirm or cancel so a shared stall is absorbed first.
            return;
        }
        let max_buf = self.max_buffer_size;
        let confirm = self.gap_confirm_samples;
        let (buffer, pending_gap) = match device_type {
            DeviceType::Microphone => (&mut self.mic_buffer, &mut self.mic_pending_gap),
            DeviceType::System => (&mut self.system_buffer, &mut self.system_pending_gap),
        };
        let ready = pending_gap
            .as_ref()
            .is_some_and(|pending| pending.last_end.saturating_sub(pending.first_end) >= confirm);
        if ready {
            // Real gap persisted across normal pacing; insert silence right before the post-gap chunk.
            let confirmed = pending_gap.take().unwrap();
            let insert_at = confirmed.offset.min(buffer.len());
            let pad = (confirmed.min_gap as usize).min(max_buf.saturating_sub(buffer.len()));
            if pad > 0 {
                let tail: Vec<f32> = buffer.drain(insert_at..).collect();
                buffer.extend(std::iter::repeat(0.0).take(pad));
                buffer.extend(tail);
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn absorb_common_stall(&mut self) {
        let (Some(mic_gap), Some(sys_gap)) = (self.mic_pending_gap, self.system_pending_gap) else {
            return;
        };
        let confirm = self.gap_confirm_samples;
        let both_persisted = mic_gap.last_end.saturating_sub(mic_gap.first_end) >= confirm
            && sys_gap.last_end.saturating_sub(sys_gap.first_end) >= confirm;
        if !both_persisted {
            return;
        }
        let shift = mic_gap.min_gap.min(sys_gap.min_gap);
        if shift <= self.gap_tolerance_samples {
            return;
        }
        // Both streams jumped forward together and persisted past confirm (e.g. process/CPU stall
        // with dropped audio): shift the timeline origin instead of injecting silence into both tracks.
        self.timeline_origin_samples = self
            .timeline_origin_samples
            .map(|origin| origin.saturating_add(shift));
        self.common_stall_shift_samples = self.common_stall_shift_samples.saturating_add(shift);
        let tolerance = self.gap_tolerance_samples;
        for pending in [&mut self.mic_pending_gap, &mut self.system_pending_gap] {
            if let Some(gap) = pending.as_mut() {
                gap.min_gap = gap.min_gap.saturating_sub(shift);
                gap.first_end = gap.first_end.saturating_sub(shift);
                gap.last_end = gap.last_end.saturating_sub(shift);
                if gap.min_gap <= tolerance {
                    *pending = None;
                }
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    #[cfg_attr(not(test), allow(dead_code))]
    fn add_samples(&mut self, device_type: DeviceType, samples: Vec<f32>) {
        if samples.is_empty() {
            return;
        }
        match device_type {
            DeviceType::Microphone => {
                if self.mic_paused && self.system_seen && self.mic_buffer.is_empty() && !self.system_buffer.is_empty() {
                    let pad = self.system_buffer.len().min(self.max_buffer_size);
                    self.mic_buffer.extend(std::iter::repeat(0.0).take(pad));
                }
                self.mic_paused = false;
                self.mic_seen = true;
                self.mic_buffer.extend(samples);
            }
            DeviceType::System => {
                if self.system_paused && self.mic_seen && self.system_buffer.is_empty() && !self.mic_buffer.is_empty() {
                    let pad = self.mic_buffer.len().min(self.max_buffer_size);
                    self.system_buffer.extend(std::iter::repeat(0.0).take(pad));
                }
                self.system_paused = false;
                self.system_seen = true;
                self.system_buffer.extend(samples);
            }
        }

        self.trim_overflow();
    }

    #[cfg(not(target_os = "linux"))]
    fn trim_overflow(&mut self) {
        if self.mic_buffer.len() > self.max_buffer_size {
            let drop_count = self.mic_buffer.len() - self.max_buffer_size;
            self.mic_dropped_samples += drop_count as u64;
            self.mic_buffer.drain(0..drop_count);
            if let Some(pending) = self.mic_pending_gap.as_mut() {
                if drop_count > pending.offset {
                    self.mic_pending_gap = None;
                } else {
                    pending.offset -= drop_count;
                }
            }
        }
        if self.system_buffer.len() > self.max_buffer_size {
            let drop_count = self.system_buffer.len() - self.max_buffer_size;
            self.system_dropped_samples += drop_count as u64;
            self.system_buffer.drain(0..drop_count);
            if let Some(pending) = self.system_pending_gap.as_mut() {
                if drop_count > pending.offset {
                    self.system_pending_gap = None;
                } else {
                    pending.offset -= drop_count;
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn add_samples_at(&mut self, role: DeviceType, samples: Vec<f32>, position: u64) {
        if samples.is_empty() { return; }
        let mut cursor = *self.position.get_or_insert(position);
        if !self.emitted && position < cursor {
            cursor = position;
            self.position = Some(position);
        }
        let (buffer, dropped) = match role {
            DeviceType::Microphone => (&mut self.mic_buffer, &mut self.mic_dropped_samples),
            DeviceType::System => (&mut self.system_buffer, &mut self.system_dropped_samples),
        };
        let end = buffer.back().map_or(cursor, |packet| packet.start + packet.samples.len() as u64).max(cursor);
        let skip = end.saturating_sub(position).min(samples.len() as u64) as usize;
        if skip == samples.len() { return; }
        // Gaps consume timeline, not storage that recovered speech needs.
        let buffered: usize = buffer.iter().map(|packet| packet.samples.len()).sum();
        let accepted = (samples.len() - skip).min(self.max_buffer_size - buffered);
        *dropped += (samples.len() - skip - accepted) as u64;
        if accepted > 0 {
            buffer.push_back(PositionedAudio {
                start: position + skip as u64,
                samples: samples.into_iter().skip(skip).take(accepted).collect(),
            });
        }
    }

    #[cfg(target_os = "linux")]
    fn extract_aligned(&mut self, flush: bool) -> Option<(Vec<f32>, Vec<f32>)> {
        let cursor = self.position?;
        let ends = [&self.mic_buffer, &self.system_buffer].map(|buffer|
            buffer.back().map_or(cursor, |packet| packet.start + packet.samples.len() as u64));
        let available = ends[0].max(ends[1]) - cursor;
        if available == 0 || (!flush && available < self.window_size_samples as u64) { return None; }
        let count = available.min(self.window_size_samples as u64) as usize;
        let end = cursor + count as u64;
        // Pad a lagging role only once the other is a full second past this window. Capture
        // sources differ in delivery latency (150-330 ms measured on PipeWire), and padding sooner
        // zero-filled the window and then discarded the real samples when they arrived.
        if !flush && ends[0].min(ends[1]) < end && ends[0].max(ends[1]) < end + LINUX_MAX_STREAM_LEAD_SAMPLES {
            return None;
        }
        let take = |buffer: &mut VecDeque<PositionedAudio>| {
            let mut samples = vec![0.0; count];
            while let Some(packet) = buffer.front_mut() {
                if packet.start >= end { break; }
                let offset = (packet.start - cursor) as usize;
                let take = packet.samples.len().min(count - offset);
                for (output, input) in samples[offset..offset + take].iter_mut().zip(packet.samples.drain(..take)) {
                    *output = input;
                }
                packet.start += take as u64;
                if packet.samples.is_empty() { buffer.pop_front(); }
                else { break; }
            }
            samples
        };
        let result = (take(&mut self.mic_buffer), take(&mut self.system_buffer));
        self.emitted = true;
        *self.position.as_mut().unwrap() += count as u64;
        Some(result)
    }

    fn take_dropped_samples(&mut self) -> (u64, u64) {
        let dropped = (self.mic_dropped_samples, self.system_dropped_samples);
        self.mic_dropped_samples = 0;
        self.system_dropped_samples = 0;
        dropped
    }

    #[cfg(not(target_os = "linux"))]
    fn can_mix(&self, flush: bool) -> bool {
        let mic_len = self.mic_buffer.len();
        let sys_len = self.system_buffer.len();
        if flush {
            return mic_len > 0 || sys_len > 0;
        }
        let both_ready = mic_len >= self.window_size_samples && sys_len >= self.window_size_samples;
        if both_ready {
            return true;
        }
        let max_len = mic_len.max(sys_len);
        let pending_in_window = [self.mic_pending_gap, self.system_pending_gap]
            .into_iter()
            .flatten()
            .any(|gap| gap.offset < self.window_size_samples);
        if pending_in_window {
            // Wait briefly for a delayed burst to catch up (or a real gap to confirm)
            // before emitting samples past the candidate gap boundary.
            return max_len >= self.window_size_samples + self.max_stream_lead_samples;
        }
        if self.mic_seen && self.system_seen {
            // Wait for the lagging stream instead of zero-padding on every jittered
            // window (which stretches the saved recording past wall-clock time). Only
            // pad once the leader is a full second past the window boundary.
            max_len >= self.window_size_samples + self.max_stream_lead_samples
        } else {
            max_len >= self.window_size_samples
        }
    }

    #[cfg(not(target_os = "linux"))]
    fn extract_window(&mut self, flush: bool) -> Option<(Vec<f32>, Vec<f32>)> {
        if !self.can_mix(flush) {
            return None;
        }

        if !flush {
            // If one stream stopped delivering packets (for example WASAPI loopback
            // during silence) and the leader hit the lead limit, mark the silent side
            // as inactive so the caller drains the leader's backlog window by window
            // instead of keeping ~1s of stale audio when the silent stream resumes.
            let lead_limit = self.window_size_samples + self.max_stream_lead_samples;
            if self.mic_buffer.len() < self.window_size_samples
                && self.system_buffer.len() >= lead_limit
            {
                self.mic_seen = false;
                self.mic_paused = true;
                self.mic_pending_gap = None;
            }
            if self.system_buffer.len() < self.window_size_samples
                && self.mic_buffer.len() >= lead_limit
            {
                self.system_seen = false;
                self.system_paused = true;
                self.system_pending_gap = None;
            }
        }

        let target_len = if flush {
            self.mic_buffer
                .len()
                .max(self.system_buffer.len())
                .min(self.window_size_samples)
        } else {
            self.window_size_samples
        };

        let drain_or_pad = |buffer: &mut VecDeque<f32>| {
            if buffer.len() >= target_len {
                buffer.drain(0..target_len).collect()
            } else if !buffer.is_empty() {
                let mut padded: Vec<f32> = buffer.drain(..).collect();
                padded.resize(target_len, 0.0);
                padded
            } else {
                vec![0.0; target_len]
            }
        };

        let mic_window = drain_or_pad(&mut self.mic_buffer);
        let sys_window = drain_or_pad(&mut self.system_buffer);
        for pending in [&mut self.mic_pending_gap, &mut self.system_pending_gap] {
            if let Some(gap) = pending.as_mut() {
                if target_len > gap.offset {
                    *pending = None;
                } else {
                    gap.offset -= target_len;
                }
            }
        }
        self.emitted_samples += target_len as u64;
        Some((mic_window, sys_window))
    }

}

/// Simple audio mixer without aggressive ducking
/// Combines mic + system audio with basic clipping prevention
struct ProfessionalAudioMixer;

impl ProfessionalAudioMixer {
    fn new(_sample_rate: u32) -> Self {
        Self
    }

    fn mix_window(&mut self, mic_window: &[f32], sys_window: &[f32]) -> Vec<f32> {
        // Handle different lengths (already padded by extract_window, but defensive)
        let max_len = mic_window.len().max(sys_window.len());
        let mut mixed = Vec::with_capacity(max_len);

        // Professional mixing with soft scaling to prevent distortion
        // Uses proportional scaling instead of hard clamping to avoid artifacts
        for i in 0..max_len {
            let mic = mic_window.get(i).copied().unwrap_or(0.0);
            let sys = sys_window.get(i).copied().unwrap_or(0.0);

            // Pre-scale system audio to 70% to leave headroom
            // This prevents constant soft scaling which can cause pumping artifacts
            // Mic is normalized to -23 LUFS (already optimal), system needs reduction
            let sys_scaled = sys * 1.0;
            let _mic_scaled = mic * 0.8;  // Reserved for future mic scaling

            // Sum without ducking - mic stays at full volume, system slightly reduced
            let sum = mic + sys_scaled;

            // CRITICAL FIX: Soft scaling prevents distortion artifacts
            // If the sum would exceed ±1.0, scale down PROPORTIONALLY
            // This avoids hard clipping distortion that sounds like "radio breaks"
            let sum_abs = sum.abs();
            let mixed_sample = if sum_abs > 1.0 {
                // Scale down to fit within ±1.0
                sum / sum_abs
            } else {
                sum
            };

            mixed.push(mixed_sample);
        }

        mixed
    }
}

/// RNNoise on the microphone. Off: Whisper handles noise well by itself.
const RNNOISE_APPLY_ENABLED: bool = false;

/// Simplified audio capture without broadcast channels
#[derive(Clone)]
pub struct AudioCapture {
    device: Arc<AudioDevice>,
    state: Arc<RecordingState>,
    sample_rate: u32,        // Original device sample rate
    channels: u16,
    chunk_counter: Arc<std::sync::atomic::AtomicU64>,
    device_type: DeviceType,
    recording_sender: Option<mpsc::UnboundedSender<AudioChunk>>,
    needs_resampling: bool,  // Flag if resampling is required
    // CRITICAL FIX: Persistent resampler to preserve energy across chunks
    resampler: Arc<std::sync::Mutex<Option<SincFixedIn<f32>>>>,
    // Buffering for variable-size chunks → fixed-size resampler input
    resampler_input_buffer: Arc<std::sync::Mutex<Vec<f32>>>,
    resampler_chunk_size: usize,  // Fixed chunk size for resampler (512 samples)
    // Audio enhancement processors (microphone only)
    noise_suppressor: Arc<std::sync::Mutex<Option<NoiseSuppressionProcessor>>>,
    high_pass_filter: Arc<std::sync::Mutex<Option<HighPassFilter>>>,
    // EBU R128 normalizer for microphone audio (per-device, stateful)
    normalizer: Arc<std::sync::Mutex<Option<LoudnessNormalizer>>>,
    #[cfg(target_os = "linux")]
    fallback_clock: Arc<std::sync::Mutex<(Option<f64>, u64)>>,
}

impl AudioCapture {
    pub fn new(
        device: Arc<AudioDevice>,
        state: Arc<RecordingState>,
        sample_rate: u32,
        channels: u16,
        device_type: DeviceType,
        recording_sender: Option<mpsc::UnboundedSender<AudioChunk>>,
    ) -> Self {
        // CRITICAL FIX: Detect if resampling is needed
        // Pipeline expects 48kHz, but Bluetooth devices often report 8kHz, 16kHz, or 44.1kHz
        const TARGET_SAMPLE_RATE: u32 = 48000;
        let needs_resampling = sample_rate != TARGET_SAMPLE_RATE;

        // Detect device kind (Bluetooth vs Wired) for adaptive processing
        // Use reasonable defaults for buffer size (512 samples is typical)
        let device_kind = super::device_detection::InputDeviceKind::detect(&device.name, 512, sample_rate);

        if needs_resampling {
            warn!(
                "⚠️ SAMPLE RATE MISMATCH DETECTED ⚠️"
            );
            warn!(
                "🔄 [{:?}] Audio device '{}' ({:?}) reports {} Hz (pipeline expects {} Hz)",
                device_type, device.name, device_kind, sample_rate, TARGET_SAMPLE_RATE
            );
            warn!(
                "🔄 Automatic resampling will be applied: {} Hz → {} Hz",
                sample_rate, TARGET_SAMPLE_RATE
            );

            // Log which resampling strategy will be used
            let ratio = TARGET_SAMPLE_RATE as f64 / sample_rate as f64;
            let strategy = if ratio >= 2.0 {
                "High-quality upsampling (sinc_len=512, Cubic interpolation)"
            } else if ratio >= 1.5 {
                "Moderate upsampling (sinc_len=384, Cubic)"
            } else if ratio > 1.0 {
                "Small upsampling (sinc_len=256, Linear)"
            } else if ratio <= 0.5 {
                "Anti-aliased downsampling (sinc_len=512, Cubic)"
            } else {
                "Moderate downsampling (sinc_len=384, Linear)"
            };
            info!("   Resampling strategy: {}", strategy);
        } else {
            info!(
                "✅ [{:?}] Audio device '{}' ({:?}) uses {} Hz (matches pipeline)",
                device_type, device.name, device_kind, sample_rate
            );
        }

        // Initialize audio enhancement processors for MICROPHONE ONLY
        // System audio doesn't need enhancement (already clean)
        let (noise_suppressor, high_pass_filter, normalizer) = if matches!(device_type, DeviceType::Microphone) {
            // Initialize noise suppression (RNNoise) at 48kHz - CONDITIONAL based on flag
            let ns = if RNNOISE_APPLY_ENABLED {
                match NoiseSuppressionProcessor::new(TARGET_SAMPLE_RATE) {
                    Ok(processor) => {
                        info!("✅ RNNoise noise suppression ENABLED for microphone '{}' (10-15 dB reduction)", device.name);
                        Some(processor)
                    }
                    Err(e) => {
                        warn!("⚠️ Failed to create noise suppressor: {}, continuing without noise suppression", e);
                        None
                    }
                }
            } else {
                info!("ℹ️ RNNoise noise suppression DISABLED for microphone '{}' (flag: RNNOISE_APPLY_ENABLED=false)", device.name);
                info!("   Whisper handles noise well internally - RNNoise is optional");
                None
            };

            // Initialize high-pass filter (removes rumble below 80 Hz)
            let hpf = {
                let filter = HighPassFilter::new(TARGET_SAMPLE_RATE, 80.0);
                info!("✅ High-pass filter initialized for microphone '{}' (cutoff: 80 Hz)", device.name);
                Some(filter)
            };

            // Initialize EBU R128 normalizer (professional loudness standard)
            let norm = match LoudnessNormalizer::new(1, TARGET_SAMPLE_RATE) {
                Ok(normalizer) => {
                    info!("✅ EBU R128 normalizer initialized for microphone '{}' (target: -23 LUFS)", device.name);
                    Some(normalizer)
                }
                Err(e) => {
                    warn!("⚠️ Failed to create normalizer for microphone: {}, normalization disabled", e);
                    None
                }
            };

            (ns, hpf, norm)
        } else {
            // System audio: no enhancement needed
            info!("ℹ️ System audio '{}' captured raw (no enhancement)", device.name);
            (None, None, None)
        };

        // CRITICAL FIX: Initialize persistent resampler to preserve energy across chunks
        // Creating a new resampler per chunk causes energy amplification and incorrect output sizes
        // Use fixed chunk size of 512 samples with buffering for variable-size input
        const RESAMPLER_CHUNK_SIZE: usize = 512;

        let resampler = if needs_resampling {
            let ratio = TARGET_SAMPLE_RATE as f64 / sample_rate as f64;

            // Adaptive parameters based on sample rate ratio (same logic as resample_audio)
            let (sinc_len, interpolation_type, oversampling) = if ratio >= 2.0 {
                (512, SincInterpolationType::Cubic, 512)
            } else if ratio >= 1.5 {
                (384, SincInterpolationType::Cubic, 384)
            } else if ratio > 1.0 {
                (256, SincInterpolationType::Linear, 256)
            } else if ratio <= 0.5 {
                (512, SincInterpolationType::Cubic, 512)
            } else {
                (384, SincInterpolationType::Linear, 384)
            };

            let params = SincInterpolationParameters {
                sinc_len,
                f_cutoff: 0.95,
                interpolation: interpolation_type,
                oversampling_factor: oversampling,
                window: WindowFunction::BlackmanHarris2,
            };

            match SincFixedIn::<f32>::new(
                ratio,
                2.0,  // Maximum relative deviation
                params,
                RESAMPLER_CHUNK_SIZE,
                1,    // Mono
            ) {
                Ok(resampler) => {
                    info!("✅ Persistent resampler initialized for '{}' ({}Hz → {}Hz, chunk_size={})",
                          device.name, sample_rate, TARGET_SAMPLE_RATE, RESAMPLER_CHUNK_SIZE);
                    info!("   Buffering enabled for variable-size chunks (e.g., 320, 512, 1024, etc.)");
                    Some(resampler)
                }
                Err(e) => {
                    warn!("⚠️ Failed to create persistent resampler: {}, will use fallback", e);
                    None
                }
            }
        } else {
            None
        };

        Self {
            #[cfg(target_os = "linux")]
            fallback_clock: Arc::new(std::sync::Mutex::new((None, 0))),
            device,
            state,
            sample_rate,
            channels,
            chunk_counter: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            device_type,
            recording_sender,
            needs_resampling,
            resampler: Arc::new(std::sync::Mutex::new(resampler)),
            resampler_input_buffer: Arc::new(std::sync::Mutex::new(Vec::with_capacity(RESAMPLER_CHUNK_SIZE * 2))),
            resampler_chunk_size: RESAMPLER_CHUNK_SIZE,
            noise_suppressor: Arc::new(std::sync::Mutex::new(noise_suppressor)),
            high_pass_filter: Arc::new(std::sync::Mutex::new(high_pass_filter)),
            normalizer: Arc::new(std::sync::Mutex::new(normalizer)),
            // Using global recording time for sync
        }
    }

    /// Process audio data directly from callback
    pub fn process_audio_data(&self, data: &[f32]) {
        self.process_audio_data_with_timestamp(data, None);
    }

    #[cfg(target_os = "linux")]
    pub(super) fn process_audio_data_at(&self, data: &[f32], timestamp: f64) {
        self.process_audio_data_with_timestamp(data, Some(timestamp));
    }

    fn process_audio_data_with_timestamp(&self, data: &[f32], timestamp: Option<f64>) {
        // Check if still recording
        if !self.state.is_recording() || (cfg!(target_os = "linux") && self.state.is_paused()) {
            return;
        }

        // Convert to mono if needed
        let mut mono_data = if self.channels > 1 {
            audio_to_mono(data, self.channels)
        } else {
            data.to_vec()
        };

        // CRITICAL FIX: Resample to 48kHz if device uses different sample rate
        // This fixes Bluetooth devices (like Sony WH-1000XM4) that report 16kHz or 44.1kHz
        // Without this, audio is sped up 3x and VAD fails
        //
        // IMPORTANT: Uses PERSISTENT resampler with BUFFERING to preserve energy across chunks
        // Creating a new resampler per chunk causes energy amplification (173.5% RMS)
        // Buffering handles variable chunk sizes (320, 512, 1024, etc.) by accumulating to fixed 512-sample chunks
        const TARGET_SAMPLE_RATE: u32 = 48000;
        if self.needs_resampling {
            let before_len = mono_data.len();
            // The RMS below only feeds the diagnostic log written every 100th chunk.
            let chunk_id = self.chunk_counter.load(std::sync::atomic::Ordering::SeqCst);
            let log_this_chunk = chunk_id % 100 == 0;
            let before_rms = if log_this_chunk && !mono_data.is_empty() {
                (mono_data.iter().map(|&x| x * x).sum::<f32>() / mono_data.len() as f32).sqrt()
            } else {
                0.0
            };

            // Use persistent resampler with buffering to handle variable chunk sizes
            let mut resampled_output = Vec::new();
            let mut fallback_input: Option<Vec<f32>> = None;
            let mut used_persistent_resampler = false;

            if let Ok(mut buffer_lock) = self.resampler_input_buffer.lock() {
                // Add new samples to buffer
                buffer_lock.extend_from_slice(&mono_data);

                // Process complete chunks through the resampler
                if let Ok(mut resampler_lock) = self.resampler.lock() {
                    if let Some(ref mut resampler) = *resampler_lock {
                        used_persistent_resampler = true;

                        // Process as many complete chunks as we have.
                        // PERFORMANCE: the resampler reads each chunk straight
                        // from the buffer (one channel = one slice) and the
                        // consumed samples are drained once at the end, instead
                        // of collecting a new Vec and wrapping it per chunk.
                        let chunk_size = self.resampler_chunk_size;
                        let mut consumed = 0;
                        while buffer_lock.len() - consumed >= chunk_size {
                            let waves_in = [&buffer_lock[consumed..consumed + chunk_size]];

                            match resampler.process(&waves_in, None) {
                                Ok(mut waves_out) => {
                                    consumed += chunk_size;
                                    if let Some(output) = waves_out.pop() {
                                        resampled_output.extend_from_slice(&output);
                                    }
                                }
                                Err(e) => {
                                    warn!("⚠️ Persistent resampler processing failed: {}", e);
                                    // Preserve the unconsumed buffered audio for the fallback
                                    // instead of dropping a full chunk and resampling only the latest slice.
                                    used_persistent_resampler = false;
                                    fallback_input = Some(buffer_lock.drain(consumed..).collect());
                                    consumed = 0;
                                    break;
                                }
                            }
                        }
                        if consumed > 0 {
                            buffer_lock.drain(..consumed);
                        }
                        // Remaining samples in buffer will be processed in next iteration
                    } else {
                        fallback_input = Some(std::mem::take(&mut *buffer_lock));
                    }
                }
            }

            // CRITICAL: Only update mono_data if we got output from persistent resampler
            // If buffer is accumulating (< 512 samples), skip this chunk - data is safely buffered
            // and will be processed in next iteration with proper resampling
            let has_resampled_output = !resampled_output.is_empty();

            if let Some(input) = fallback_input {
                // Keep any chunks already produced by the persistent resampler before the failure.
                let mut combined = resampled_output;
                combined.extend(super::audio_processing::resample_audio(
                    &input,
                    self.sample_rate,
                    TARGET_SAMPLE_RATE,
                ));
                mono_data = combined;
            } else if has_resampled_output {
                mono_data = resampled_output;
            } else if !used_persistent_resampler {
                mono_data = super::audio_processing::resample_audio(
                    &mono_data,
                    self.sample_rate,
                    TARGET_SAMPLE_RATE,
                );
            } else {
                // Buffering: samples are accumulating in buffer, waiting for 512-sample chunk
                // Don't send partial/unprocessed data - return early
                // Audio is NOT lost - it's in the buffer and will be processed next iteration
                return;
            }

            // Log resampling only occasionally to avoid spam
            if log_this_chunk && has_resampled_output {
                let after_len = mono_data.len();
                let after_rms = if !mono_data.is_empty() {
                    (mono_data.iter().map(|&x| x * x).sum::<f32>() / mono_data.len() as f32).sqrt()
                } else {
                    0.0
                };
                let ratio = TARGET_SAMPLE_RATE as f64 / self.sample_rate as f64;
                let rms_preservation = if before_rms > 0.0 { (after_rms / before_rms) * 100.0 } else { 100.0 };

                let buffer_size = if let Ok(buf) = self.resampler_input_buffer.lock() {
                    buf.len()
                } else {
                    0
                };

                info!(
                    "🔄 [{:?}] Persistent buffered resampler: {}Hz → {}Hz (ratio: {:.2}x)",
                    self.device_type,
                    self.sample_rate,
                    TARGET_SAMPLE_RATE,
                    ratio
                );
                info!(
                    "   Chunk {}: {} → {} samples, RMS preservation: {:.1}%, buffer: {}",
                    chunk_id,
                    before_len,
                    after_len,
                    rms_preservation,
                    buffer_size
                );
            }
        }

        // AUDIO ENHANCEMENT PIPELINE (Microphone Only)
        // Processing order is critical: high-pass → noise suppression → normalization
        // This ensures noise is removed before being amplified by the normalizer
        if matches!(self.device_type, DeviceType::Microphone) {
            // STEP 1: Apply high-pass filter to remove low-frequency rumble (< 80 Hz)
            if let Ok(mut hpf_lock) = self.high_pass_filter.lock() {
                if let Some(ref mut filter) = *hpf_lock {
                    // PERFORMANCE: filtered in place, no copy per chunk.
                    filter.process_in_place(&mut mono_data);
                }
            }

            // STEP 2: Apply RNNoise noise suppression (10-15 dB reduction) - CONDITIONAL
            if RNNOISE_APPLY_ENABLED {
                if let Ok(mut ns_lock) = self.noise_suppressor.lock() {
                    if let Some(ref mut suppressor) = *ns_lock {
                        let before_len = mono_data.len();
                        mono_data = suppressor.process(&mono_data);
                        let after_len = mono_data.len();

                        // CRITICAL MONITORING: Track buffer health
                        let chunk_id = self.chunk_counter.load(std::sync::atomic::Ordering::SeqCst);
                        if chunk_id % 100 == 0 {
                            let buffered = suppressor.buffered_samples();
                            let length_delta = (before_len as i32 - after_len as i32).abs();

                            debug!("🔇 Noise suppression health: in={}, out={}, delta={}, buffered={}, RMS={:.4}",
                                   before_len, after_len, length_delta, buffered,
                                   if !mono_data.is_empty() {
                                       (mono_data.iter().map(|&x| x * x).sum::<f32>() / mono_data.len() as f32).sqrt()
                                   } else { 0.0 });

                            // WARN if accumulating samples (potential latency buildup)
                            if buffered > 1000 {
                                warn!("⚠️ RNNoise accumulating samples: {} buffered (potential latency issue!)",
                                      buffered);
                            }

                            // WARN if significant length mismatch
                            if length_delta > 50 {
                                warn!("⚠️ RNNoise length mismatch: input={} output={} (delta={})",
                                      before_len, after_len, length_delta);
                            }
                        }
                    }
                }
            }

            // STEP 3: Apply EBU R128 normalization (professional loudness standard)
            if let Ok(mut normalizer_lock) = self.normalizer.lock() {
                if let Some(ref mut normalizer) = *normalizer_lock {
                    mono_data = normalizer.normalize_loudness(&mono_data);

                    // Log normalization occasionally for debugging
                    let chunk_id = self.chunk_counter.load(std::sync::atomic::Ordering::SeqCst);
                    if chunk_id % 200 == 0 && !mono_data.is_empty() {
                        let rms = (mono_data.iter().map(|&x| x * x).sum::<f32>() / mono_data.len() as f32).sqrt();
                        let peak = mono_data.iter().map(|&x| x.abs()).fold(0.0f32, f32::max);
                        debug!("🎤 After normalization chunk {}: RMS={:.4}, Peak={:.4}", chunk_id, rms, peak);
                    }
                }
            }
        }

        // Create audio chunk with stream-specific timestamp (get ID first for logging)
        let chunk_id = self.chunk_counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);

        // RAW AUDIO: No gain applied here - will be applied AFTER mixing
        // This prevents amplifying system audio bleed-through in the microphone

        // DIAGNOSTIC: Log audio levels for debugging (especially mic issues)
        // if chunk_id % 100 == 0 && !mono_data.is_empty() {
        //     let raw_rms = (mono_data.iter().map(|&x| x * x).sum::<f32>() / mono_data.len() as f32).sqrt();
        //     let raw_peak = mono_data.iter().map(|&x| x.abs()).fold(0.0f32, f32::max);

        //         info!("🎙️ [{:?}] Chunk {} - Raw: RMS={:.6}, Peak={:.6}",
        //               self.device_type, chunk_id, raw_rms, raw_peak);

        //     // Warn if microphone is completely silent
        //     if matches!(self.device_type, DeviceType::Microphone) && raw_rms == 0.0 && raw_peak == 0.0 {
        //         warn!("⚠️ Microphone producing ZERO audio - check permissions or hardware!");
        //     }
        // }
        // else if chunk_id % 100 == 0 && matches!(self.device_type, DeviceType::System) {
        //     let raw_rms = (mono_data.iter().map(|&x| x * x).sum::<f32>() / mono_data.len() as f32).sqrt();
        //     let raw_peak = mono_data.iter().map(|&x| x.abs()).fold(0.0f32, f32::max);
        //     info!("🔊 [{:?}] Chunk {} - Raw: RMS={:.6}, Peak={:.6}",
        //       self.device_type, chunk_id, raw_rms, raw_peak);
            
        //     // Warn if system audio is completely silent
        //     if raw_rms == 0.0 && raw_peak == 0.0 {
        //         warn!("⚠️ System audio producing ZERO audio - check permissions or hardware!");
        //     }
        // }

        // Use active recording timestamp (excluding paused time) for proper synchronization
        #[cfg(not(target_os = "linux"))]
        let timestamp = timestamp.unwrap_or_else(|| self.state.get_active_recording_duration().unwrap_or(0.0));
        #[cfg(target_os = "linux")]
        let timestamp = timestamp.unwrap_or_else(|| {
            // ALSA callback jitter must not become gaps in its single-role recording.
            let mut clock = self.fallback_clock.lock_or_recover();
            let origin = *clock.0.get_or_insert_with(||
                (self.state.get_active_recording_duration().unwrap_or(0.0) - mono_data.len() as f64 / 48000.0).max(0.0));
            let timestamp = origin + clock.1 as f64 / 48000.0;
            clock.1 += mono_data.len() as u64;
            timestamp
        });

        // RAW AUDIO CHUNK: No gain applied - will be mixed and gained downstream
        // Use 48kHz if we resampled, otherwise use original rate
        let audio_chunk = AudioChunk {
            data: mono_data,  // Raw audio (resampled if needed), no gain yet
            sample_rate: if self.needs_resampling { 48000 } else { self.sample_rate },
            timestamp,
            chunk_id,
            device_type: self.device_type,
        };

        // NOTE: Raw audio is NOT sent to recording saver to prevent echo
        // Only the mixed audio (from AudioPipeline) is saved to file (see pipeline.rs:726-736)
        // This ensures we only record once: mic + system properly mixed
        // Individual raw streams go only to the transcription pipeline below

        // Send to processing pipeline for transcription
        if let Err(e) = self.state.send_audio_chunk(audio_chunk) {
            // Check if this is the "pipeline not ready" error
            if e.to_string().contains("Audio pipeline not ready") {
                // This is expected during initialization, just log it as debug
                debug!("Audio pipeline not ready yet, skipping chunk {}", chunk_id);
                return;
            }

            warn!("Failed to send audio chunk: {}", e);
            // More specific error handling based on failure reason
            let error = if e.to_string().contains("channel closed") {
                AudioError::ChannelClosed
            } else if e.to_string().contains("full") {
                AudioError::BufferOverflow
            } else {
                AudioError::ProcessingFailed
            };
            self.state.report_error(error);
        } else {
            debug!("Sent audio chunk {} ({} samples)", chunk_id, data.len());
        }
    }

    /// Flushes any trailing samples retained in `resampler_input_buffer` when a
    /// non-48 kHz capture ends so the final spoken syllable is not discarded.
    pub fn flush_resampler(&self) {
        if !self.needs_resampling {
            return;
        }
        let trailing = {
            let Ok(mut buffer_lock) = self.resampler_input_buffer.lock() else {
                return;
            };
            if buffer_lock.is_empty() {
                return;
            }
            std::mem::take(&mut *buffer_lock)
        };
        let real_frames = trailing.len();
        const TARGET_SAMPLE_RATE: u32 = 48000;
        let expected_out = ((real_frames as f64 * TARGET_SAMPLE_RATE as f64)
            / self.sample_rate.max(1) as f64)
            .round() as usize;

        let mut flushed = if let Ok(mut resampler_lock) = self.resampler.lock() {
            if let Some(ref mut resampler) = *resampler_lock {
                let mut padded = trailing;
                padded.resize(self.resampler_chunk_size, 0.0);
                let waves_in = [&padded[..]];
                match resampler.process(&waves_in, None) {
                    Ok(mut waves_out) => waves_out.pop().unwrap_or_default(),
                    Err(_) => super::audio_processing::resample_audio(
                        &padded[..real_frames],
                        self.sample_rate,
                        TARGET_SAMPLE_RATE,
                    ),
                }
            } else {
                super::audio_processing::resample_audio(
                    &trailing,
                    self.sample_rate,
                    TARGET_SAMPLE_RATE,
                )
            }
        } else {
            return;
        };

        flushed.truncate(expected_out);
        if flushed.is_empty() {
            return;
        }

        if matches!(self.device_type, DeviceType::Microphone) {
            if let Ok(mut hpf_lock) = self.high_pass_filter.lock() {
                if let Some(ref mut filter) = *hpf_lock {
                    filter.process_in_place(&mut flushed);
                }
            }
            if let Ok(mut normalizer_lock) = self.normalizer.lock() {
                if let Some(ref mut normalizer) = *normalizer_lock {
                    flushed = normalizer.normalize_loudness(&flushed);
                }
            }
        }

        let chunk_id = self.chunk_counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let timestamp = self.state.get_recording_duration().unwrap_or(0.0);
        let _ = self.state.send_audio_chunk(AudioChunk {
            data: flushed,
            sample_rate: TARGET_SAMPLE_RATE,
            timestamp,
            chunk_id,
            device_type: self.device_type,
        });
    }

    /// Handle stream errors with enhanced disconnect detection
    pub fn handle_stream_error(&self, error: cpal::StreamError) {
        error!("Audio stream error for {}: {}", self.device.name, error);

        let error_str = error.to_string().to_lowercase();

        // Enhanced error detection for device disconnection
        let audio_error = if error_str.contains("device is no longer available")
            || error_str.contains("device not found")
            || error_str.contains("device disconnected")
            || error_str.contains("no such device")
            || error_str.contains("device unavailable")
            || error_str.contains("device removed")
        {
            warn!("🔌 Device disconnect detected for: {}", self.device.name);
            AudioError::DeviceDisconnected
        } else if error_str.contains("permission") || error_str.contains("access denied") {
            AudioError::PermissionDenied
        } else if error_str.contains("channel closed") {
            AudioError::ChannelClosed
        } else if error_str.contains("stream") && error_str.contains("failed") {
            AudioError::StreamFailed
        } else {
            warn!("Unknown audio error: {}", error);
            AudioError::StreamFailed
        };

        self.state.report_error(audio_error);
    }
}

#[cfg(test)]
mod resampling_tests {
    use super::*;

    #[test]
    fn non_48khz_microphones_preserve_signal_and_flush_trailing_samples() {
        for (rate, chunk_ms) in [(16_000u32, 20usize), (22_050, 20), (24_000, 20), (44_100, 20)] {
            let state = RecordingState::new();
            state.start_recording().unwrap();
            let (tx, mut rx) = mpsc::unbounded_channel();
            state.set_audio_sender(tx);
            let device = Arc::new(AudioDevice::new(
                "Mic".into(),
                super::super::devices::DeviceType::Input,
            ));
            let capture = AudioCapture::new(device, state.clone(), rate, 1, DeviceType::Microphone, None);

            // 1.5s sine wave (not an exact multiple of 512 for every rate).
            let total_in = (rate as f32 * 1.5) as usize;
            let chunk_len = ((rate as usize * chunk_ms) / 1000).max(1);
            let input: Vec<f32> = (0..total_in)
                .map(|i| 0.3 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin())
                .collect();
            for chunk in input.chunks(chunk_len) {
                capture.process_audio_data(chunk);
            }
            capture.flush_resampler();

            let mut out = Vec::new();
            while let Ok(chunk) = rx.try_recv() {
                assert_eq!(chunk.sample_rate, 48_000);
                out.extend_from_slice(&chunk.data);
            }
            let out_secs = out.len() as f64 / 48_000.0;
            // After flushing the tail buffer, only the sinc filter group delay (~10-20ms) remains.
            assert!(
                (1.47..=1.52).contains(&out_secs),
                "rate {rate} produced {out_secs:.4}s for 1.5s input"
            );
            let mid = &out[out.len() / 4..(out.len() * 3) / 4];
            let crossings = mid.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
            let est_freq = crossings as f64 * 48_000.0 / mid.len().max(1) as f64;
            assert!(
                (est_freq - 440.0).abs() < 5.0,
                "rate {rate} frequency shifted to {est_freq:.1}Hz"
            );
        }
    }
}

#[derive(Clone, Copy)]
enum VadOperation {
    Process,
    Flush,
}

#[derive(Default)]
struct PipelineLogStats {
    emitted: u64,
    short: u64,
    vad_process_invalid_data_failures: u64,
    vad_process_inference_failures: u64,
    vad_flush_invalid_data_failures: u64,
    vad_flush_inference_failures: u64,
    send_failures: u64,
    duration_sum_ms: f64,
    duration_min_ms: Option<f64>,
    duration_max_ms: f64,
}

impl PipelineLogStats {
    fn record_segment(&mut self, duration_ms: f64) {
        self.emitted += 1;
        self.duration_sum_ms += duration_ms;
        self.duration_min_ms = Some(self.duration_min_ms.map_or(duration_ms, |min| min.min(duration_ms)));
        self.duration_max_ms = self.duration_max_ms.max(duration_ms);
    }

    fn record_vad_failure(&mut self, operation: VadOperation, error: &anyhow::Error) {
        let invalid_data = error.chain().any(|cause| {
            matches!(
                cause.downcast_ref::<silero_rs::VadError>(),
                Some(silero_rs::VadError::InvalidData)
            )
        });
        match (operation, invalid_data) {
            (VadOperation::Process, true) => self.vad_process_invalid_data_failures += 1,
            (VadOperation::Process, false) => self.vad_process_inference_failures += 1,
            (VadOperation::Flush, true) => self.vad_flush_invalid_data_failures += 1,
            (VadOperation::Flush, false) => self.vad_flush_inference_failures += 1,
        }
    }

    fn snapshot_and_reset(&mut self) -> Self {
        std::mem::take(self)
    }
}

/// VAD-driven audio processing pipeline
/// Uses Voice Activity Detection to segment speech in real-time and send only speech to Whisper
pub struct AudioPipeline {
    receiver: mpsc::UnboundedReceiver<AudioChunk>,
    transcription_sender: mpsc::UnboundedSender<AudioChunk>,
    state: Arc<RecordingState>,
    mic_vad: ContinuousVadProcessor,
    system_vad: ContinuousVadProcessor,
    sample_rate: u32,
    chunk_id_counter: u64,
    last_summary_time: std::time::Instant,
    log_stats: PipelineLogStats,
    // PROFESSIONAL AUDIO MIXING: Ring buffer + RMS-based mixer
    ring_buffer: AudioMixerRingBuffer,
    mixer: ProfessionalAudioMixer,
    // Recording sender for pre-mixed audio
    recording_sender_for_mixed: Option<mpsc::UnboundedSender<AudioChunk>>,
}

impl AudioPipeline {
    pub fn new(
        receiver: mpsc::UnboundedReceiver<AudioChunk>,
        transcription_sender: mpsc::UnboundedSender<AudioChunk>,
        state: Arc<RecordingState>,
        target_chunk_duration_ms: u32,
        sample_rate: u32,
        mic_device_name: String,
        mic_device_kind: super::device_detection::InputDeviceKind,
        system_device_name: String,
        system_device_kind: super::device_detection::InputDeviceKind,
    ) -> Result<Self> {
        // Log device characteristics for adaptive buffering
        info!("🎛️ AudioPipeline initializing with device characteristics:");
        info!("   Mic: '{}' ({:?}) - Buffer: {:?}",
              mic_device_name, mic_device_kind, mic_device_kind.buffer_timeout());
        info!("   System: '{}' ({:?}) - Buffer: {:?}",
              system_device_name, system_device_kind, system_device_kind.buffer_timeout());

        // Device kind information can be used for adaptive buffering in the future
        // For now, we log it for monitoring and potential optimization
        let _ = (mic_device_name, mic_device_kind, system_device_name, system_device_kind);

        // Create VAD processor. The VAD processor handles 48kHz->16kHz resampling
        // internally.
        //
        // Redemption time is how long a silence must last before the VAD closes a
        // speech segment, so it decides how long the audio clips handed to the ASR
        // engine are. Conversational speech pauses constantly for breath and
        // mid-sentence thought, and every pause longer than this becomes a segment
        // boundary and therefore a separate transcription request.
        //
        // This was 400ms, which fragmented a 26-minute meeting into 322 requests with
        // a median length of 3.5s. Whisper is a fixed 30-second-window model: below
        // that it zero-pads the window and leans on its language-model prior, which
        // was trained on web subtitles, so short clips come back as memorised
        // boilerplate ("subscribe to the channel", "thank you") instead of speech.
        // Measured on a real recording, 47% of segment boundaries sat in the
        // 0.42-0.75s range that a longer redemption bridges.
        //
        // 500ms is the live-path policy (see the constant's doc comment). The
        // batch value (2000ms, `import.rs`/`retranscription.rs`) was tried here
        // first, but under continuous system audio it kept a VAD segment open
        // indefinitely and withheld live transcript emission, so live and batch
        // deliberately diverge. Bounded live segments under continuous speech
        // are tracked in #756.
        // Two sessions keep microphone and system speech on separate timelines.
        // Transcription stays on the single shared engine (see the worker): a second
        // Whisper/Parakeet context would duplicate model memory on Apple Silicon.
        let mic_vad = ContinuousVadProcessor::new(sample_rate, VAD_REDEMPTION_TIME_MS)?;
        let system_vad = ContinuousVadProcessor::new(sample_rate, VAD_REDEMPTION_TIME_MS)?;
        info!(
            "VAD-driven pipeline: mic and system segmented separately (redemption_time={}ms), recording stays mixed",
            VAD_REDEMPTION_TIME_MS
        );

        // Initialize professional audio mixing components
        let ring_buffer = AudioMixerRingBuffer::new(sample_rate);
        let mixer = ProfessionalAudioMixer::new(sample_rate);

        // Note: target_chunk_duration_ms is ignored - VAD controls segmentation now
        let _ = target_chunk_duration_ms;

        Ok(Self {
            receiver,
            transcription_sender,
            state,
            mic_vad,
            system_vad,
            sample_rate,
            chunk_id_counter: 0,
            last_summary_time: std::time::Instant::now(),
            log_stats: PipelineLogStats::default(),
            // Initialize professional audio mixing
            ring_buffer,
            mixer,
            recording_sender_for_mixed: None,  // Will be set by manager
        })
    }

    /// Run the VAD-driven audio processing pipeline
    pub async fn run(mut self) -> Result<()> {
        info!("VAD-driven audio pipeline started - segments sent in real-time based on speech detection");

        // CRITICAL FIX: Continue processing until channel is closed, not based on recording state
        // This ensures ALL chunks are processed during shutdown, fixing premature meeting completion
        // Previous bug: Loop checked `while self.state.is_recording()` which caused early exit when
        // stop_recording() was called, losing flush signals and remaining chunks in the pipeline
        loop {
            let wait = std::time::Duration::from_millis(50);
            // Receive audio chunks with timeout
            match tokio::time::timeout(
                wait,
                self.receiver.recv()
            ).await {
                Ok(Some(chunk)) => {
                    // PERFORMANCE: Check for flush signal (special chunk with ID >= u64::MAX - 10)
                    // Multiple flush signals may be sent to ensure processing
                    if chunk.chunk_id >= u64::MAX - 10 {
                        info!("📥 Received FLUSH signal #{} - flushing VAD processor", u64::MAX - chunk.chunk_id);
                        self.flush_remaining_audio()?;
                        // Continue processing to handle any remaining chunks
                        continue;
                    }

                    if self.last_summary_time.elapsed() >= std::time::Duration::from_secs(60) {
                        self.emit_log_summary(false);
                    }

                    #[cfg(target_os = "linux")]
                    self.ring_buffer.add_samples_at(chunk.device_type, chunk.data,
                        (chunk.timestamp * self.sample_rate as f64).round().max(0.0) as u64);
                    #[cfg(not(target_os = "linux"))]
                    self.ring_buffer.add_samples_at(chunk.device_type, chunk.data, chunk.timestamp);
                    self.mix_ready(false, chunk.timestamp);

                }
                Ok(None) => break,
                Err(_) => continue,
            }
        }

        self.flush_remaining_audio()?;
        self.emit_log_summary(true);
        info!("VAD-driven audio pipeline ended");
        Ok(())
    }

    fn mix_ready(&mut self, flush: bool, timestamp: f64) {
        loop {
            #[cfg(target_os = "linux")]
            let window = self.ring_buffer.extract_aligned(flush);
            #[cfg(not(target_os = "linux"))]
            let window = self.ring_buffer.extract_window(flush);
            let Some((mic, system)) = window else { break; };
            #[cfg(target_os = "linux")]
            let timestamp = { let _ = timestamp; (self.ring_buffer.position.unwrap() - mic.len() as u64) as f64 / self.sample_rate as f64 };
            self.emit_mixed_window(&mic, &system, timestamp);
        }
    }

    fn emit_mixed_window(&mut self, mic_window: &[f32], sys_window: &[f32], timestamp: f64) {
        // Simple mixing without aggressive ducking
        let mixed_clean = self.mixer.mix_window(mic_window, sys_window);

        // NO POST-GAIN NEEDED: Microphone already normalized by EBU R128 to -23 LUFS
        // This is broadcast-standard loudness (Netflix/YouTube/Spotify level)
        // System audio at natural levels
        // Previous 2x gain was causing excessive limiting/distortion
        let mixed_with_gain = mixed_clean;

        // Speech is segmented per channel so each transcript keeps its source.
        // The mixed buffer below is only the recording file.
        self.segment_channel(mic_window, DeviceType::Microphone);
        self.segment_channel(sys_window, DeviceType::System);

        // STEP 4: Send mixed audio for recording (WAV file)
        if let Some(ref sender) = self.recording_sender_for_mixed {
            let recording_chunk = AudioChunk {
                data: mixed_with_gain, // moved: the mixed window is not used after this send
                sample_rate: self.sample_rate,
                timestamp,
                chunk_id: self.chunk_id_counter,
                device_type: DeviceType::Microphone,  // Mixed audio
            };
            let _ = sender.send(recording_chunk);
        }
    }

    fn flush_remaining_audio(&mut self) -> Result<()> {
        self.mix_ready(true, 0.0);
        self.flush_channel(DeviceType::Microphone);
        self.flush_channel(DeviceType::System);
        Ok(())
    }

    fn segment_channel(&mut self, samples: &[f32], device_type: DeviceType) {
        let (processed, in_speech) = match device_type {
            DeviceType::Microphone => (self.mic_vad.process_audio(samples), self.mic_vad.is_in_speech()),
            DeviceType::System => (self.system_vad.process_audio(samples), self.system_vad.is_in_speech()),
        };
        match processed {
            Ok(segments) => {
                // One atomic stamp per window with speech, read by the meeting-end detector.
                if in_speech || !segments.is_empty() {
                    super::speech_activity::mark(device_type);
                }
                self.send_speech_segments(segments, device_type)
            }
            Err(error) => self.log_stats.record_vad_failure(VadOperation::Process, &error),
        }
    }

    fn flush_channel(&mut self, device_type: DeviceType) {
        let flushed = match device_type {
            DeviceType::Microphone => self.mic_vad.flush(),
            DeviceType::System => self.system_vad.flush(),
        };
        match flushed {
            Ok(segments) => self.send_speech_segments(segments, device_type),
            Err(error) => self.log_stats.record_vad_failure(VadOperation::Flush, &error),
        }
    }

    fn send_speech_segments(&mut self, segments: Vec<super::vad::SpeechSegment>, device_type: DeviceType) {
        for segment in segments {
            let duration_ms = segment.end_timestamp_ms - segment.start_timestamp_ms;
            if segment.samples.len() >= 800 {
                self.log_stats.record_segment(duration_ms);
                let transcription_chunk = AudioChunk {
                    data: segment.samples,
                    sample_rate: 16000,
                    timestamp: segment.start_timestamp_ms / 1000.0,
                    chunk_id: self.chunk_id_counter,
                    device_type,
                };
                if self.transcription_sender.send(transcription_chunk).is_err() {
                    self.log_stats.send_failures += 1;
                } else {
                    self.chunk_id_counter += 1;
                }
            } else {
                self.log_stats.short += 1;
            }
        }
    }

    fn emit_log_summary(&mut self, final_summary: bool) {
        let stats = self.log_stats.snapshot_and_reset();
        let (mic_dropped, system_dropped) = self.ring_buffer.take_dropped_samples();
        let mean_duration_ms = if stats.emitted == 0 {
            0.0
        } else {
            stats.duration_sum_ms / stats.emitted as f64
        };
        if final_summary {
            info!("Audio pipeline summary; emitted={}, short={}, vad_process_invalid_data_failures={}, vad_process_inference_failures={}, vad_flush_invalid_data_failures={}, vad_flush_inference_failures={}, send_failures={}, mic_dropped_samples={}, system_dropped_samples={}, segment_min_ms={:.1}, segment_mean_ms={:.1}, segment_max_ms={:.1}", stats.emitted, stats.short, stats.vad_process_invalid_data_failures, stats.vad_process_inference_failures, stats.vad_flush_invalid_data_failures, stats.vad_flush_inference_failures, stats.send_failures, mic_dropped, system_dropped, stats.duration_min_ms.unwrap_or(0.0), mean_duration_ms, stats.duration_max_ms);
        } else if stats.vad_process_invalid_data_failures > 0 || stats.vad_process_inference_failures > 0 || stats.vad_flush_invalid_data_failures > 0 || stats.vad_flush_inference_failures > 0 || stats.send_failures > 0 || mic_dropped > 0 || system_dropped > 0 {
            warn!("Audio pipeline summary; emitted={}, short={}, vad_process_invalid_data_failures={}, vad_process_inference_failures={}, vad_flush_invalid_data_failures={}, vad_flush_inference_failures={}, send_failures={}, mic_dropped_samples={}, system_dropped_samples={}", stats.emitted, stats.short, stats.vad_process_invalid_data_failures, stats.vad_process_inference_failures, stats.vad_flush_invalid_data_failures, stats.vad_flush_inference_failures, stats.send_failures, mic_dropped, system_dropped);
        } else {
            debug!("Audio pipeline summary; emitted={}, short={}, segment_min_ms={:.1}, segment_mean_ms={:.1}, segment_max_ms={:.1}", stats.emitted, stats.short, stats.duration_min_ms.unwrap_or(0.0), mean_duration_ms, stats.duration_max_ms);
        }
        self.last_summary_time = std::time::Instant::now();
    }

}

/// Simple audio pipeline manager
pub struct AudioPipelineManager {
    pipeline_handle: Option<JoinHandle<Result<()>>>,
    audio_sender: Option<mpsc::UnboundedSender<AudioChunk>>,
}

impl AudioPipelineManager {
    pub fn new() -> Self {
        Self {
            pipeline_handle: None,
            audio_sender: None,
        }
    }

    /// Start the audio pipeline with device information for adaptive buffering
    pub fn start(
        &mut self,
        state: Arc<RecordingState>,
        transcription_sender: mpsc::UnboundedSender<AudioChunk>,
        target_chunk_duration_ms: u32,
        sample_rate: u32,
        recording_sender: Option<mpsc::UnboundedSender<AudioChunk>>,
        mic_device_name: String,
        mic_device_kind: super::device_detection::InputDeviceKind,
        system_device_name: String,
        system_device_kind: super::device_detection::InputDeviceKind,
    ) -> Result<()> {
        // Log device information for adaptive buffering
        info!("🎙️ Starting pipeline with device info:");
        info!("   Microphone: '{}' ({:?})", mic_device_name, mic_device_kind);
        info!("   System Audio: '{}' ({:?})", system_device_name, system_device_kind);

        // Create audio processing channel
        let (audio_sender, audio_receiver) = mpsc::unbounded_channel::<AudioChunk>();


        // Create and start pipeline with device information for adaptive mixing
        let mut pipeline = AudioPipeline::new(
            audio_receiver,
            transcription_sender,
            state.clone(),
            target_chunk_duration_ms,
            sample_rate,
            mic_device_name,
            mic_device_kind,
            system_device_name,
            system_device_kind,
        )?;
        state.set_audio_sender(audio_sender.clone());

        // CRITICAL FIX: Connect recording sender to receive pre-mixed audio
        // This ensures both mic AND system audio are captured in recordings
        pipeline.recording_sender_for_mixed = recording_sender;

        let handle = tokio::spawn(async move {
            pipeline.run().await
        });

        self.pipeline_handle = Some(handle);
        self.audio_sender = Some(audio_sender);

        info!("Audio pipeline manager started with mixed audio recording");
        Ok(())
    }

    /// Stop the audio pipeline
    pub async fn stop(&mut self) -> Result<()> {
        // Drop the sender to close the pipeline
        self.audio_sender = None;

        // Wait for pipeline to finish
        if let Some(handle) = self.pipeline_handle.take() {
            match handle.await {
                Ok(result) => result,
                Err(e) => {
                    error!("Pipeline task failed: {}", e);
                    Ok(())
                }
            }
        } else {
            Ok(())
        }
    }

    /// Force immediate flush of accumulated audio and stop pipeline
    /// PERFORMANCE CRITICAL: Eliminates 30+ second shutdown delays
    pub async fn force_flush_and_stop(&mut self) -> Result<()> {
        info!("🚀 Force flushing pipeline - processing ALL accumulated audio immediately");

        // If we have a sender, send a special flush signal first
        if let Some(sender) = &self.audio_sender {
            // Create a special flush chunk to trigger immediate processing
            let flush_chunk = AudioChunk {
                data: vec![], // Empty data signals flush
                sample_rate: 16000,
                timestamp: 0.0,
                chunk_id: u64::MAX, // Special ID to indicate flush
                device_type: super::recording_state::DeviceType::Microphone,
            };

            if let Err(e) = sender.send(flush_chunk) {
                warn!("Failed to send flush signal: {}", e);
            } else {
                info!("📤 Sent flush signal to pipeline");

                // PERFORMANCE OPTIMIZATION: Reduced wait time from 50ms to 20ms
                // Pipeline should process flush signal very quickly
                tokio::time::sleep(tokio::time::Duration::from_millis(20)).await;

                // Send multiple flush signals to ensure the pipeline catches it
                // This aggressive approach eliminates shutdown delay issues
                for i in 0..3 {
                    let additional_flush = AudioChunk {
                        data: vec![],
                        sample_rate: 16000,
                        timestamp: 0.0,
                        chunk_id: u64::MAX - (i as u64),
                        device_type: super::recording_state::DeviceType::Microphone,
                    };
                    let _ = sender.send(additional_flush);
                }

                info!("📤 Sent additional flush signals for reliability");
                tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
            }
        }

        // Now stop normally
        self.stop().await
    }
}

#[cfg(test)]
mod tests {
    use super::{PipelineLogStats, VadOperation};

    #[test]
    fn logging_pipeline_diagnostics_aggregate_and_reset() {
        let mut stats = PipelineLogStats::default();
        stats.record_segment(10.0);
        stats.record_segment(30.0);
        stats.short = 1;
        for operation in [VadOperation::Process, VadOperation::Flush] {
            stats.record_vad_failure(
                operation,
                &anyhow::Error::from(silero_rs::VadError::InvalidData),
            );
            stats.record_vad_failure(operation, &anyhow::anyhow!("opaque VAD failure"));
        }
        let snapshot = stats.snapshot_and_reset();
        assert_eq!(snapshot.emitted, 2);
        assert_eq!(snapshot.short, 1);
        assert_eq!(snapshot.vad_process_invalid_data_failures, 1);
        assert_eq!(snapshot.vad_process_inference_failures, 1);
        assert_eq!(snapshot.vad_flush_invalid_data_failures, 1);
        assert_eq!(snapshot.vad_flush_inference_failures, 1);
        assert_eq!(snapshot.duration_min_ms, Some(10.0));
        assert_eq!(snapshot.duration_max_ms, 30.0);
        assert_eq!(snapshot.duration_sum_ms / snapshot.emitted as f64, 20.0);
        let reset = stats.snapshot_and_reset();
        assert_eq!(reset.vad_process_invalid_data_failures, 0);
        assert_eq!(reset.vad_process_inference_failures, 0);
        assert_eq!(reset.vad_flush_invalid_data_failures, 0);
        assert_eq!(reset.vad_flush_inference_failures, 0);
    }
}

impl Default for AudioPipelineManager {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(test)]
mod policy_tests {
    use super::*;

    #[test]
    fn test_live_vad_redemption_matches_pro_policy() {
        // Live uses the established 500ms pause policy; it does not bound
        // uninterrupted speech. Batch import/retranscription use 2000ms.
        // See #679 and #756.
        assert_eq!(VAD_REDEMPTION_TIME_MS, 500);
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn jittered_streams_keep_wall_clock_duration_and_flush_tail() {
        for alt_lag_ms in [50usize, 100, 200] {
            let mut ring = AudioMixerRingBuffer::new(48000);
            let mut emitted = 0usize;
            let mut mic_sent = 0usize;
            let mut sys_sent = 0usize;
            let target = 60 * 48000usize;
            let lag = alt_lag_ms * 48;
            let mut w = 0usize;
            while mic_sent < target || sys_sent < target {
                let (dm, ds) = if w % 2 == 0 {
                    ((target - mic_sent).min(28800), (target - sys_sent).min(28800 - lag))
                } else {
                    ((target - mic_sent).min(28800 - lag), (target - sys_sent).min(28800))
                };
                if dm > 0 {
                    ring.add_samples(DeviceType::Microphone, vec![0.1; dm]);
                    mic_sent += dm;
                }
                if ds > 0 {
                    ring.add_samples(DeviceType::System, vec![0.1; ds]);
                    sys_sent += ds;
                }
                while let Some((m, _)) = ring.extract_window(false) {
                    emitted += m.len();
                }
                w += 1;
            }
            while let Some((m, _)) = ring.extract_window(true) {
                emitted += m.len();
            }
            assert_eq!(emitted, target, "lag {alt_lag_ms}ms stretched audio");
        }

        // Stopped counterpart still advances once leader exceeds window + 1s lead.
        let mut ring = AudioMixerRingBuffer::new(48000);
        ring.add_samples(DeviceType::Microphone, vec![1.0; 28800]);
        ring.add_samples(DeviceType::System, vec![1.0; 100]);
        assert!(ring.extract_window(false).is_none());
        ring.add_samples(DeviceType::Microphone, vec![1.0; 48000]);
        assert!(ring.extract_window(false).is_some());
        assert!(!ring.system_seen);
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn stopped_system_stream_drains_lead_and_realigns_after_10s_silence() {
        let rate = 48000usize;
        let window = 28800usize; // 600ms
        let step = 960usize; // 20ms
        let mut ring = AudioMixerRingBuffer::new(rate as u32);
        let mut mic_out = Vec::new();
        let mut sys_out = Vec::new();

        let drain = |ring: &mut AudioMixerRingBuffer,
                     mic_out: &mut Vec<f32>,
                     sys_out: &mut Vec<f32>,
                     flush: bool| {
            while let Some((m, s)) = ring.extract_window(flush) {
                mic_out.extend(m);
                sys_out.extend(s);
            }
        };

        // Both active for 1.8s (3 exact windows).
        for _ in 0..90 {
            ring.add_samples(DeviceType::Microphone, vec![0.1; step]);
            ring.add_samples(DeviceType::System, vec![0.2; step]);
            drain(&mut ring, &mut mic_out, &mut sys_out, false);
        }

        // System loopback stops completely for 10s while mic keeps sending.
        for _ in 0..500 {
            ring.add_samples(DeviceType::Microphone, vec![0.1; step]);
            drain(&mut ring, &mut mic_out, &mut sys_out, false);
        }
        assert!(
            !ring.system_seen,
            "silent system stream should be marked inactive after lead limit"
        );
        assert!(
            ring.mic_buffer.len() < window,
            "mic backlog must be drained instead of holding ~1s: {} samples",
            ring.mic_buffer.len()
        );

        // Both streams resume simultaneously at t = 11.8s with markers.
        let mut mic_marker = vec![0.1; step];
        mic_marker[0] = 0.7;
        let mut sys_marker = vec![0.2; step];
        sys_marker[0] = 0.9;
        // System arrives at t = 11.8s alongside mic (before mic's t = 11.8s packet is appended):
        // pre-padding matches the 19,200 buffered samples from t = 11.4s..11.8s, giving exact alignment.
        ring.add_samples(DeviceType::System, sys_marker);
        ring.add_samples(DeviceType::Microphone, mic_marker);
        drain(&mut ring, &mut mic_out, &mut sys_out, false);

        for _ in 0..30 {
            ring.add_samples(DeviceType::Microphone, vec![0.1; step]);
            ring.add_samples(DeviceType::System, vec![0.2; step]);
            drain(&mut ring, &mut mic_out, &mut sys_out, false);
        }
        drain(&mut ring, &mut mic_out, &mut sys_out, true);

        let mic_pos = mic_out
            .iter()
            .position(|&s| (s - 0.7).abs() < 1e-6)
            .expect("mic marker present");
        let sys_pos = sys_out
            .iter()
            .position(|&s| (s - 0.9).abs() < 1e-6)
            .expect("system marker present");
        let delta = mic_pos.abs_diff(sys_pos);
        assert_eq!(delta, 0, "markers drifted by {delta} samples after 10s silence");

        // Also check reverse arrival order (mic's packet arrives first in the same 20ms tick):
        // drift is bounded to that single 20ms packet instead of ~1s.
        let mut ring = AudioMixerRingBuffer::new(rate as u32);
        let mut mic_out = Vec::new();
        let mut sys_out = Vec::new();
        for _ in 0..90 {
            ring.add_samples(DeviceType::Microphone, vec![0.1; step]);
            ring.add_samples(DeviceType::System, vec![0.2; step]);
            drain(&mut ring, &mut mic_out, &mut sys_out, false);
        }
        for _ in 0..500 {
            ring.add_samples(DeviceType::Microphone, vec![0.1; step]);
            drain(&mut ring, &mut mic_out, &mut sys_out, false);
        }
        let mut mic_marker = vec![0.1; step];
        mic_marker[0] = 0.7;
        let mut sys_marker = vec![0.2; step];
        sys_marker[0] = 0.9;
        ring.add_samples(DeviceType::Microphone, mic_marker);
        ring.add_samples(DeviceType::System, sys_marker);
        drain(&mut ring, &mut mic_out, &mut sys_out, true);
        let mic_pos = mic_out.iter().position(|&s| (s - 0.7).abs() < 1e-6).unwrap();
        let sys_pos = sys_out.iter().position(|&s| (s - 0.9).abs() < 1e-6).unwrap();
        assert_eq!(mic_pos.abs_diff(sys_pos), step);
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn short_and_repeated_system_gaps_stay_aligned_and_preserve_duration() {
        let rate = 48_000usize;
        let step = 960usize; // 20ms
        let total_steps = 750usize; // 15.0s
        let mut ring = AudioMixerRingBuffer::new(rate as u32);
        let mut mic_out = Vec::new();
        let mut sys_out = Vec::new();

        // System silent gaps: 0.3s, 0.9s, 0.3s, and 0.6s (in 20ms ticks).
        let gaps: &[(usize, usize)] = &[
            (100, 115), // 2.0s..2.3s (0.3s)
            (200, 245), // 4.0s..4.9s (0.9s)
            (350, 365), // 7.0s..7.3s (0.3s)
            (500, 530), // 10.0s..10.6s (0.6s)
        ];
        // Simultaneous marker right after each gap finishes.
        let marker_ticks: &[(usize, f32)] = &[
            (115, 0.61),
            (245, 0.72),
            (365, 0.83),
            (530, 0.94),
        ];

        for tick in 0..total_steps {
            let end_ts = ((tick + 1) * step) as f64 / rate as f64;
            let marker = marker_ticks.iter().find(|&&(t, _)| t == tick).map(|&(_, v)| v);
            let mut mic_chunk = vec![0.1; step];
            if let Some(value) = marker {
                mic_chunk[0] = value;
            }
            ring.add_samples_at(DeviceType::Microphone, mic_chunk, end_ts);

            let in_gap = gaps.iter().any(|&(start, end)| tick >= start && tick < end);
            if !in_gap {
                let mut sys_chunk = vec![0.2; step];
                if let Some(value) = marker {
                    sys_chunk[0] = value;
                }
                ring.add_samples_at(DeviceType::System, sys_chunk, end_ts);
            }
            while let Some((m, s)) = ring.extract_window(false) {
                mic_out.extend(m);
                sys_out.extend(s);
            }
        }
        while let Some((m, s)) = ring.extract_window(true) {
            mic_out.extend(m);
            sys_out.extend(s);
        }

        // Duration preserved exactly (15.0s).
        assert_eq!(mic_out.len(), total_steps * step);
        assert_eq!(sys_out.len(), total_steps * step);

        // Drift after every resumption stays within 100ms (4800 samples).
        let max_drift = rate / 10;
        for &(tick, value) in marker_ticks {
            let expected = tick * step;
            let mic_pos = mic_out
                .iter()
                .position(|&s| (s - value).abs() < 1e-6)
                .expect("mic marker present");
            let sys_pos = sys_out
                .iter()
                .position(|&s| (s - value).abs() < 1e-6)
                .expect("system marker present");
            let drift = mic_pos.abs_diff(sys_pos);
            assert!(
                drift <= max_drift,
                "tick {tick}: drift {drift} exceeded {max_drift} (mic={mic_pos}, sys={sys_pos}, expected={expected})"
            );
            assert_eq!(mic_pos, expected);
            assert_eq!(sys_pos, expected);
        }

        // Small jitter below the 100ms tolerance does not inject silence or stretch duration.
        let mut ring = AudioMixerRingBuffer::new(rate as u32);
        let mut emitted = 0usize;
        for tick in 0..300usize {
            let base_end = ((tick + 1) * step) as f64 / rate as f64;
            ring.add_samples_at(DeviceType::Microphone, vec![0.1; step], base_end);
            let jitter = if tick % 2 == 0 { 0.08 } else { 0.0 };
            ring.add_samples_at(DeviceType::System, vec![0.2; step], base_end + jitter);
            while let Some((m, _)) = ring.extract_window(false) {
                emitted += m.len();
            }
        }
        while let Some((m, _)) = ring.extract_window(true) {
            emitted += m.len();
        }
        assert_eq!(emitted, 300 * step);
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn delayed_delivery_bursts_do_not_stretch_or_drift() {
        let rate = 48_000usize;
        let step = 960usize; // 20ms
        let total_steps = 750usize; // 15.0s
        let mut ring = AudioMixerRingBuffer::new(rate as u32);
        let mut mic_out = Vec::new();
        let mut sys_out = Vec::new();
        let mut delayed_sys: Vec<Vec<f32>> = Vec::new();

        // System delivery stalls without losing samples:
        // 0.3s burst at t = 2.0s..2.3s (15 chunks) and 0.9s burst at t = 6.0s..6.9s (45 chunks).
        let delays: &[(usize, usize)] = &[
            (100, 115), // 0.3s delayed, delivered at tick 115
            (300, 345), // 0.9s delayed, delivered at tick 345
        ];
        // Simultaneous markers placed during/after each burst (original capture positions preserved).
        let marker_ticks: &[(usize, f32)] = &[
            (100, 0.51),
            (120, 0.62),
            (300, 0.73),
            (350, 0.84),
        ];

        for tick in 0..total_steps {
            let end_ts = ((tick + 1) * step) as f64 / rate as f64;
            let marker = marker_ticks.iter().find(|&&(t, _)| t == tick).map(|&(_, v)| v);

            let mut mic_chunk = vec![0.1; step];
            if let Some(value) = marker {
                mic_chunk[0] = value;
            }
            ring.add_samples_at(DeviceType::Microphone, mic_chunk, end_ts);

            let mut sys_chunk = vec![0.2; step];
            if let Some(value) = marker {
                sys_chunk[0] = value;
            }
            let in_delay = delays.iter().any(|&(start, end)| tick >= start && tick < end);
            if in_delay {
                delayed_sys.push(sys_chunk);
            } else {
                // Flush the held burst at the current processing timestamp before the live chunk.
                for held in delayed_sys.drain(..) {
                    ring.add_samples_at(DeviceType::System, held, end_ts);
                }
                ring.add_samples_at(DeviceType::System, sys_chunk, end_ts);
            }

            while let Some((m, s)) = ring.extract_window(false) {
                mic_out.extend(m);
                sys_out.extend(s);
            }
        }
        while let Some((m, s)) = ring.extract_window(true) {
            mic_out.extend(m);
            sys_out.extend(s);
        }

        // Exact duration preserved (no silence injected for delayed bursts).
        assert_eq!(mic_out.len(), total_steps * step);
        assert_eq!(sys_out.len(), total_steps * step);

        // Zero permanent drift (well within 100ms tolerance).
        let max_drift = rate / 10;
        for &(tick, value) in marker_ticks {
            let expected = tick * step;
            let mic_pos = mic_out
                .iter()
                .position(|&s| (s - value).abs() < 1e-6)
                .expect("mic marker present");
            let sys_pos = sys_out
                .iter()
                .position(|&s| (s - value).abs() < 1e-6)
                .expect("system marker present");
            assert!(
                mic_pos.abs_diff(sys_pos) <= max_drift,
                "tick {tick}: drift {} exceeded {max_drift}",
                mic_pos.abs_diff(sys_pos)
            );
            assert_eq!(mic_pos, expected);
            assert_eq!(sys_pos, expected);
        }
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn common_process_stall_does_not_stretch_audio() {
        let rate = 48_000usize;
        let step = 960usize; // 20ms
        let mut ring = AudioMixerRingBuffer::new(rate as u32);
        let mut mic_out = Vec::new();
        let mut sys_out = Vec::new();

        // Both streams jump +3.5s together at tick 150 (simulating a CPU/encoder stall).
        let stall_secs = 3.5;
        let total_steps = 300usize; // 6.0s of real audio samples
        for tick in 0..total_steps {
            let extra = if tick >= 150 { stall_secs } else { 0.0 };
            let end_ts = ((tick + 1) * step) as f64 / rate as f64 + extra;
            ring.add_samples_at(DeviceType::Microphone, vec![0.1; step], end_ts);
            ring.add_samples_at(DeviceType::System, vec![0.2; step], end_ts);
            while let Some((m, s)) = ring.extract_window(false) {
                mic_out.extend(m);
                sys_out.extend(s);
            }
        }
        while let Some((m, s)) = ring.extract_window(true) {
            mic_out.extend(m);
            sys_out.extend(s);
        }

        assert_eq!(mic_out.len(), total_steps * step);
        assert_eq!(sys_out.len(), total_steps * step);
        assert!(ring.mic_pending_gap.is_none());
        assert!(ring.system_pending_gap.is_none());
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn lossless_common_stall_followed_by_system_gap_stays_aligned() {
        let rate = 48_000usize;
        let step = 960usize; // 20ms
        let max_drift = rate / 10; // 100ms

        // Both immediate bursts (origin never shifts) and late bursts after >150ms
        // (origin shifts on confirm, then refunds as delayed samples catch up).
        for stall_ms in [300usize, 900, 3500] {
            for release_delay_ticks in [0usize, 10] {
                let stall_ticks = stall_ms / 20;
                let stall_secs = stall_ms as f64 / 1000.0;
                let sys_gap_ticks = 45usize; // 0.9s real gap only in system
                let sys_gap_start = 100 + stall_ticks + release_delay_ticks + 40;
                let sys_gap_end = sys_gap_start + sys_gap_ticks;
                let total_ticks = sys_gap_end + 40;
                let marker_tick = sys_gap_end + 5;
                let marker_val = 0.77f32;

                let mut ring = AudioMixerRingBuffer::new(rate as u32);
                let mut held_mic: Vec<Vec<f32>> = Vec::new();
                let mut held_sys: Vec<Vec<f32>> = Vec::new();
                let mut mic_out = Vec::new();
                let mut sys_out = Vec::new();
                let mut saw_origin_shift = false;

                let stall_start = 100usize;
                let stall_end = stall_start + stall_ticks;
                let release_tick = stall_end + release_delay_ticks;
                let mut wall_extra = 0.0;

                for tick in 0..total_ticks {
                    let is_marker = tick == marker_tick;
                    let mut mic_chunk = vec![0.1; step];
                    let mut sys_chunk = vec![0.2; step];
                    if is_marker {
                        mic_chunk[0] = marker_val;
                        sys_chunk[0] = marker_val;
                    }

                    if tick >= stall_start && tick < stall_end {
                        held_mic.push(mic_chunk);
                        held_sys.push(sys_chunk);
                        continue;
                    }
                    if tick == stall_end {
                        wall_extra = stall_secs;
                    }
                    let end_ts = ((tick + 1 - if tick >= stall_end { stall_ticks } else { 0 })
                        * step) as f64
                        / rate as f64
                        + wall_extra;

                    if tick == release_tick {
                        // Drain held samples on both streams at current processing timestamp.
                        let pairs: Vec<_> = held_mic.drain(..).zip(held_sys.drain(..)).collect();
                        for (m, s) in pairs {
                            ring.add_samples_at(DeviceType::Microphone, m, end_ts);
                            ring.add_samples_at(DeviceType::System, s, end_ts);
                        }
                    }

                    ring.add_samples_at(DeviceType::Microphone, mic_chunk, end_ts);
                    if tick < sys_gap_start || tick >= sys_gap_end {
                        ring.add_samples_at(DeviceType::System, sys_chunk, end_ts);
                    }
                    if ring.common_stall_shift_samples > 0 {
                        saw_origin_shift = true;
                    }
                    while let Some((m, s)) = ring.extract_window(false) {
                        mic_out.extend(m);
                        sys_out.extend(s);
                    }
                }
                while let Some((m, s)) = ring.extract_window(true) {
                    mic_out.extend(m);
                    sys_out.extend(s);
                }

                let expected_samples = (total_ticks * step) as usize;
                assert_eq!(
                    mic_out.len(),
                    expected_samples,
                    "stall={stall_ms}ms delay_ticks={release_delay_ticks}: duration stretched/shrunk"
                );
                assert_eq!(sys_out.len(), expected_samples);
                if release_delay_ticks == 0 {
                    assert!(
                        !saw_origin_shift,
                        "stall={stall_ms}ms immediate burst must not shift origin"
                    );
                } else {
                    assert!(
                        saw_origin_shift,
                        "stall={stall_ms}ms delayed burst test should exercise confirm+refund"
                    );
                }
                let mic_pos = mic_out
                    .iter()
                    .position(|&s| (s - marker_val).abs() < 1e-6)
                    .expect("mic marker present");
                let sys_pos = sys_out
                    .iter()
                    .position(|&s| (s - marker_val).abs() < 1e-6)
                    .expect("sys marker present");
                assert!(
                    mic_pos.abs_diff(sys_pos) <= max_drift,
                    "stall={stall_ms}ms delay_ticks={release_delay_ticks}: drift {} > {max_drift}",
                    mic_pos.abs_diff(sys_pos)
                );
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn single_stream_does_not_stall_waiting_for_absent_counterpart() {
        let mut ring = AudioMixerRingBuffer::new(48000);
        ring.add_samples(DeviceType::Microphone, vec![0.5; 28800]);
        let (mic, sys) = ring.extract_window(false).expect("single stream should emit");
        assert_eq!(mic.len(), 28800);
        assert!(sys.iter().all(|&s| s == 0.0));
        ring.add_samples(DeviceType::Microphone, vec![0.5; 1234]);
        let (tail_mic, tail_sys) = ring.extract_window(true).expect("flush emits tail");
        assert_eq!(tail_mic.len(), 1234);
        assert_eq!(tail_sys.len(), 1234);
    }
}
