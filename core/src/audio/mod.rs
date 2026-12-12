//! Theme-aware SFX playback, mute control, and zero-allocation haptic queuing.

use mp_runtime::prelude::*;

use crate::ui::ThemeId;

const RETRO_BEEP_WAV: &[u8] = include_bytes!("../../../assets/audio/retro_beep.wav");
const SOFT_CLICK_WAV: &[u8] = include_bytes!("../../../assets/audio/soft_click.wav");
const CHECK_ERROR_WAV: &[u8] = include_bytes!("../../../assets/audio/check_error.wav");
const WIN_JINGLE_WAV: &[u8] = include_bytes!("../../../assets/audio/win_jingle.wav");

/// Crisp keypad beep used for Retro Nokia theme interactions.
pub const CLIP_RETRO_BEEP: ClipId = ClipId(0);
/// Gentle tactile click used for Dark Minimal and Classic Paper themes.
pub const CLIP_SOFT_CLICK: ClipId = ClipId(1);
/// Subtle double-pulse error tone played on `Check` mismatches.
pub const CLIP_CHECK_ERROR: ClipId = ClipId(2);
/// Short ascending win chime played on puzzle completion.
pub const CLIP_WIN_JINGLE: ClipId = ClipId(3);

/// Delay between the first and second pulse of a `Check` error haptic (~115 ms at 60 Hz).
pub const ERROR_HAPTIC_GAP_TICKS: u8 = 7;

const QUEUE_CAP: usize = 8;

/// High-level SFX events emitted by UI and gameplay transitions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SfxCue {
    Input,
    CheckError,
    Win,
}

/// Tactile haptic primitives emitted on UI/gameplay actions and Check errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HapticCue {
    InputTap,
    ErrorPulse,
}

/// Fixed-capacity, zero-allocation stack queue for pending audio and haptic cues.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioHapticQueue {
    sfx: [Option<SfxCue>; QUEUE_CAP],
    sfx_len: usize,
    haptics: [Option<HapticCue>; QUEUE_CAP],
    haptics_len: usize,
    pending_second_error_pulse_ticks: u8,
    mute_dirty: bool,
}

impl Default for AudioHapticQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioHapticQueue {
    /// Creates an empty queue with clean mute state.
    pub const fn new() -> Self {
        Self {
            sfx: [None; QUEUE_CAP],
            sfx_len: 0,
            haptics: [None; QUEUE_CAP],
            haptics_len: 0,
            pending_second_error_pulse_ticks: 0,
            mute_dirty: false,
        }
    }

    /// Queues a sound effect cue without heap allocation.
    pub fn push_sfx(&mut self, cue: SfxCue) {
        if self.sfx_len < QUEUE_CAP {
            self.sfx[self.sfx_len] = Some(cue);
            self.sfx_len += 1;
        }
    }

    /// Queues a light tactile tap haptic.
    pub fn push_input_tap(&mut self) {
        self.push_haptic(HapticCue::InputTap);
    }

    /// Queues an immediate Check-error pulse and schedules the second pulse `ERROR_HAPTIC_GAP_TICKS` later.
    pub fn push_error_double_pulse(&mut self) {
        self.push_haptic(HapticCue::ErrorPulse);
        self.pending_second_error_pulse_ticks = ERROR_HAPTIC_GAP_TICKS;
    }

    fn push_haptic(&mut self, cue: HapticCue) {
        if self.haptics_len < QUEUE_CAP {
            self.haptics[self.haptics_len] = Some(cue);
            self.haptics_len += 1;
        }
    }

    /// Advances the double-pulse error timer by 1 fixed tick (60 Hz).
    pub fn tick(&mut self) {
        if self.pending_second_error_pulse_ticks > 0 {
            self.pending_second_error_pulse_ticks -= 1;
            if self.pending_second_error_pulse_ticks == 0 {
                self.push_haptic(HapticCue::ErrorPulse);
            }
        }
    }

    /// Marks audio mute state dirty so `AudioBus::Sfx` syncs on the next flush.
    pub fn mark_mute_dirty(&mut self) {
        self.mute_dirty = true;
    }

    /// Returns `true` and clears the flag if `AudioBus::Sfx` mute state needs syncing.
    pub fn take_mute_dirty(&mut self) -> bool {
        let dirty = self.mute_dirty;
        self.mute_dirty = false;
        dirty
    }

    /// Drains queued SFX cues into `out`, returning the count written.
    pub fn drain_sfx(&mut self, out: &mut [SfxCue; QUEUE_CAP]) -> usize {
        let count = self.sfx_len;
        for (dst, src) in out[..count].iter_mut().zip(self.sfx[..count].iter_mut()) {
            if let Some(cue) = src.take() {
                *dst = cue;
            }
        }
        self.sfx_len = 0;
        count
    }

    /// Drains queued haptic cues into `out`, returning the count written.
    pub fn drain_haptics(&mut self, out: &mut [HapticCue; QUEUE_CAP]) -> usize {
        let count = self.haptics_len;
        for (dst, src) in out[..count]
            .iter_mut()
            .zip(self.haptics[..count].iter_mut())
        {
            if let Some(cue) = src.take() {
                *dst = cue;
            }
        }
        self.haptics_len = 0;
        count
    }
}

/// Decodes and freezes all Sudoku Legacy audio assets into a shared immutable [`ClipBank`].
pub fn build_clip_bank() -> Arc<ClipBank> {
    let mut bank = ClipBank::new();
    let retro_id = bank
        .add_wav(RETRO_BEEP_WAV)
        .expect("embedded retro_beep.wav decodes");
    let soft_id = bank
        .add_wav(SOFT_CLICK_WAV)
        .expect("embedded soft_click.wav decodes");
    let error_id = bank
        .add_wav(CHECK_ERROR_WAV)
        .expect("embedded check_error.wav decodes");
    let win_id = bank
        .add_wav(WIN_JINGLE_WAV)
        .expect("embedded win_jingle.wav decodes");

    debug_assert_eq!(retro_id, CLIP_RETRO_BEEP);
    debug_assert_eq!(soft_id, CLIP_SOFT_CLICK);
    debug_assert_eq!(error_id, CLIP_CHECK_ERROR);
    debug_assert_eq!(win_id, CLIP_WIN_JINGLE);

    bank.into_shared()
}

/// Selects the theme-appropriate [`ClipId`] and gain for `cue`.
pub const fn clip_for_cue(cue: SfxCue, theme: ThemeId) -> (ClipId, f32) {
    match cue {
        SfxCue::Input => match theme {
            ThemeId::RetroNokia => (CLIP_RETRO_BEEP, 0.45),
            ThemeId::DarkMinimal | ThemeId::ClassicPaper => (CLIP_SOFT_CLICK, 0.55),
        },
        SfxCue::CheckError => (CLIP_CHECK_ERROR, 0.55),
        SfxCue::Win => (CLIP_WIN_JINGLE, 0.65),
    }
}

/// Maps a [`HapticCue`] to its MindPalace hardware [`HapticPrimitive`] and intensity (`0.0..=1.0`).
pub const fn haptic_primitive_for_cue(cue: HapticCue) -> (HapticPrimitive, f32) {
    match cue {
        HapticCue::InputTap => (HapticPrimitive::Tick, 0.65),
        HapticCue::ErrorPulse => (HapticPrimitive::Thud, 0.90),
    }
}

/// Queues decoded SFX clips on `AudioBus::Sfx` when audio is enabled (zero allocation).
pub fn dispatch_sfx(app: &mut GameApp, cues: &[SfxCue], theme: ThemeId, audio_enabled: bool) {
    if !audio_enabled || cues.is_empty() {
        return;
    }
    if let Some(audio) = app.audio_mut() {
        for &cue in cues {
            let (clip, gain) = clip_for_cue(cue, theme);
            let _ = audio.play_on_bus(clip, AudioBus::Sfx, gain, 1.0, false);
        }
    }
}

/// Synchronizes `AudioBus::Sfx` mute state with the player's Audio setting (zero allocation).
pub fn sync_sfx_mute(app: &mut GameApp, audio_enabled: bool) {
    if let Some(audio) = app.audio_mut() {
        let _ = audio.set_bus_muted(AudioBus::Sfx, !audio_enabled);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_bank_loads_all_four_wavs_with_expected_ids() {
        let bank = build_clip_bank();
        assert_eq!(bank.len(), 4);
        for clip_id in [
            CLIP_RETRO_BEEP,
            CLIP_SOFT_CLICK,
            CLIP_CHECK_ERROR,
            CLIP_WIN_JINGLE,
        ] {
            let clip = bank.get(clip_id).expect("clip exists in bank");
            assert!(clip.frames() > 0, "clip {clip_id:?} has frames");
        }
    }

    #[test]
    fn theme_aware_sfx_clip_selection() {
        assert_eq!(
            clip_for_cue(SfxCue::Input, ThemeId::RetroNokia).0,
            CLIP_RETRO_BEEP
        );
        assert_eq!(
            clip_for_cue(SfxCue::Input, ThemeId::DarkMinimal).0,
            CLIP_SOFT_CLICK
        );
        assert_eq!(
            clip_for_cue(SfxCue::Input, ThemeId::ClassicPaper).0,
            CLIP_SOFT_CLICK
        );
        assert_eq!(
            clip_for_cue(SfxCue::CheckError, ThemeId::RetroNokia).0,
            CLIP_CHECK_ERROR
        );
        assert_eq!(
            clip_for_cue(SfxCue::Win, ThemeId::ClassicPaper).0,
            CLIP_WIN_JINGLE
        );
    }

    #[test]
    fn error_haptic_emits_double_pulse_after_gap_ticks() {
        let mut queue = AudioHapticQueue::new();
        queue.push_error_double_pulse();

        let mut buf = [HapticCue::InputTap; 8];
        let immediate = queue.drain_haptics(&mut buf);
        assert_eq!(immediate, 1);
        assert_eq!(buf[0], HapticCue::ErrorPulse);

        for _ in 0..(ERROR_HAPTIC_GAP_TICKS - 1) {
            queue.tick();
            assert_eq!(queue.drain_haptics(&mut buf), 0);
        }
        queue.tick();
        let delayed = queue.drain_haptics(&mut buf);
        assert_eq!(delayed, 1);
        assert_eq!(buf[0], HapticCue::ErrorPulse);
    }
}
