//! Screen navigation, touch hit-testing, auto-save triggers, and MindPalace fixed systems.

use mp_runtime::prelude::*;
use serde::{Deserialize, Serialize};

use crate::audio::{self, AudioHapticQueue, HapticCue, SfxCue};
use crate::game::{
    CheckResult, Difficulty, PUZZLES_PER_DIFFICULTY, PuzzleSession, compute_endless_state_hash,
    endless_seed, generate_endless_board, load_board,
};
use crate::services::{SERVICE_QUEUE_CAP, ServiceCommand, ServiceQueue};
use crate::state::{SAVE_MAX_BYTES, SaveData, Screen, VictoryInfo};
use crate::ui::grid_view::{
    AllViewEntities, AppViewState, BACK_RECT, CHECK_RECT, ERASE_RECT, GRID_LEFT, GRID_SIDE,
    GRID_TOP, MENU_BACK_RECT, NOTES_RECT, PAUSE_MENU_RECT, PAUSE_RECT, PAUSE_RESUME_RECT,
    PURE_CLASSIC_INFO_RECT, PURE_CLASSIC_POPUP_RECT, SETTINGS_BACK_RECT, ToastKind, UNDO_RECT,
    VICTORY_MENU_RECT, VICTORY_NEXT_RECT, diff_btn_rect, main_menu_btn_rect, numpad_rect,
    settings_btn_rect, theme_chip_rect,
};
use crate::ui::theme::ThemeId;

/// Duration of temporary error highlight flash after manual `Check` (`1.5s` at `60 Hz`).
pub const ERROR_FLASH_TICKS: u16 = 90;

/// Duration of non-blocking toast messages (`2.5s` at `60 Hz`).
pub const TOAST_TICKS: u16 = 150;

/// Interactive actions produced by touch hit-testing across all screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    // Main Menu
    MenuContinue,
    MenuPlayNew,
    MenuHowTo,
    MenuSettings,

    // Difficulty Select / Shared Back
    SelectDifficulty(Difficulty),
    NavigateBack,

    // Settings
    ToggleAudio,
    ToggleHaptics,
    SetTheme(ThemeId),
    TogglePureClassic,
    TogglePureClassicInfo,
    DismissPureClassicInfo,
    SettingsLeaderboard,
    SettingsAchievements,
    SettingsWatchAd,

    // Victory
    VictoryNext,
    VictoryMenu,

    // Gameplay
    SelectCell(usize),
    PressDigit(u8),
    Check,
    Back,
    Pause,
    PauseResume,
    PauseMainMenu,
    Undo,
    Erase,
    ToggleNotes,
}

/// Serializable snapshot component mirroring [`GameplayState`] for deterministic `mp sim` hashes.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameplaySnapshot {
    pub screen: u8,
    pub theme: u8,
    pub pure_classic: bool,
    pub difficulty: u8,
    pub puzzle_index: u16,
    pub selected_cell: Option<u8>,
    pub notes_mode: bool,
    pub paused: bool,
    pub check_count: u32,
    pub solved: bool,
    pub cleared_total: u16,
    pub touches_handled: u32,
    pub board_hash: u64,
}

/// Complete runtime application controller attached to the `"director"` entity (non-allocating).
#[derive(Clone, Debug)]
pub struct GameplayState {
    pub screen: Screen,
    pub save: SaveData,
    pub session: PuzzleSession,
    pub selected_cell: Option<usize>,
    pub notes_mode: bool,
    pub paused: bool,
    pub elapsed_ticks: u64,
    pub error_flash_ticks: u16,
    pub toast_ticks: u16,
    pub toast_kind: ToastKind,
    pub victory_info: Option<VictoryInfo>,
    pub pure_classic_info_open: bool,
    pub audio_haptics: AudioHapticQueue,
    pub services: ServiceQueue,
    pub entities: Option<AllViewEntities>,
    pub visual_dirty: bool,
    pub displayed_secs: u64,
    pub touches_handled: u32,
    pub pending_save_buf: [u8; SAVE_MAX_BYTES],
    pub pending_save_len: usize,
    pub save_dirty: bool,
}

impl GameplayState {
    /// Creates a new application state starting on `Screen::MainMenu` with default `SaveData`.
    pub fn new(difficulty: Difficulty, puzzle_index: usize) -> Self {
        let board = load_board(difficulty, puzzle_index).expect("valid built-in puzzle");
        Self {
            screen: Screen::MainMenu,
            save: SaveData::default(),
            session: PuzzleSession::new(board),
            selected_cell: None,
            notes_mode: false,
            paused: false,
            elapsed_ticks: 0,
            error_flash_ticks: 0,
            toast_ticks: 0,
            toast_kind: ToastKind::None,
            victory_info: None,
            pure_classic_info_open: false,
            audio_haptics: AudioHapticQueue::new(),
            services: ServiceQueue::new(),
            entities: None,
            visual_dirty: true,
            displayed_secs: 0,
            touches_handled: 0,
            pending_save_buf: [0u8; SAVE_MAX_BYTES],
            pending_save_len: 0,
            save_dirty: false,
        }
    }

    /// Encodes `self.save` into the fixed `pending_save_buf` with zero heap allocations.
    pub fn encode_pending_save(&mut self) {
        if self.screen == Screen::Gameplay && !self.session.board.solved {
            let endless_seed_val = if self.session.board.difficulty == Difficulty::Endless {
                endless_seed(u32::from(self.session.board.puzzle_index))
            } else {
                0
            };
            self.save
                .store_session(&self.session, self.displayed_secs as u32, endless_seed_val);
        }
        self.pending_save_len = self.save.encode_into(&mut self.pending_save_buf);
        self.save_dirty = true;
    }

    /// Handles Android `LostFocus` / `Pause`: pauses gameplay timer, hides grid, flushes auto-save.
    pub fn handle_focus_lost(&mut self) {
        if self.screen == Screen::Gameplay && !self.session.board.solved {
            self.paused = true;
            self.toast_kind = ToastKind::Paused;
            self.toast_ticks = TOAST_TICKS;
            self.visual_dirty = true;
        }
        self.encode_pending_save();
    }

    /// Handles Android hardware/gesture Back press; returns `false` if on `MainMenu` (exit to home).
    pub fn handle_back_press(&mut self) -> bool {
        match self.screen {
            Screen::MainMenu => false,
            Screen::DifficultySelect { .. } | Screen::HowToPlay | Screen::Settings => {
                self.pure_classic_info_open = false;
                self.toast_kind = ToastKind::None;
                self.toast_ticks = 0;
                self.screen = Screen::MainMenu;
                self.visual_dirty = true;
                self.audio_haptics.push_sfx(SfxCue::Input);
                self.audio_haptics.push_input_tap();
                true
            }
            Screen::Gameplay => {
                self.apply_action(UiAction::Back);
                true
            }
            Screen::Victory => {
                self.apply_action(UiAction::VictoryMenu);
                true
            }
        }
    }

    /// Applies decoded `save_v1.bin` bytes on startup/resume.
    pub fn apply_save_bytes(&mut self, bytes: &[u8]) -> bool {
        let Ok(decoded) = SaveData::decode_from(bytes) else {
            return false;
        };
        self.save = decoded;
        self.audio_haptics.mark_mute_dirty();
        self.visual_dirty = true;
        true
    }

    fn load_new_puzzle(&mut self, difficulty: Difficulty, index: usize) {
        let board = if difficulty == Difficulty::Endless {
            Some(generate_endless_board(index as u32))
        } else {
            load_board(difficulty, index).ok()
        };
        if let Some(board) = board {
            self.session = PuzzleSession::new(board);
            self.selected_cell = None;
            self.notes_mode = false;
            self.paused = false;
            self.elapsed_ticks = 0;
            self.displayed_secs = 0;
            self.error_flash_ticks = 0;
            self.toast_kind = ToastKind::None;
            self.toast_ticks = 0;
            self.victory_info = None;
            self.screen = Screen::Gameplay;
            self.visual_dirty = true;
            self.encode_pending_save();
        }
    }

    /// Applies one decoded [`UiAction`] with zero heap allocation.
    pub fn apply_action(&mut self, action: UiAction) {
        match self.screen {
            Screen::MainMenu => match action {
                UiAction::MenuContinue => {
                    if self.save.has_any_in_progress() {
                        self.screen = Screen::DifficultySelect {
                            continue_only: true,
                        };
                        self.visual_dirty = true;
                        self.audio_haptics.push_sfx(SfxCue::Input);
                        self.audio_haptics.push_input_tap();
                    }
                }
                UiAction::MenuPlayNew => {
                    self.screen = Screen::DifficultySelect {
                        continue_only: false,
                    };
                    self.visual_dirty = true;
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                }
                UiAction::MenuHowTo => {
                    self.screen = Screen::HowToPlay;
                    self.visual_dirty = true;
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                }
                UiAction::MenuSettings => {
                    self.pure_classic_info_open = false;
                    self.toast_kind = ToastKind::None;
                    self.toast_ticks = 0;
                    self.screen = Screen::Settings;
                    self.visual_dirty = true;
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                }
                _ => {}
            },
            Screen::DifficultySelect { continue_only } => match action {
                UiAction::NavigateBack => {
                    self.screen = Screen::MainMenu;
                    self.visual_dirty = true;
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                }
                UiAction::SelectDifficulty(diff) => {
                    if continue_only {
                        if let Some((session, secs)) = self.save.restore_session(diff) {
                            self.session = session;
                            self.selected_cell = None;
                            self.notes_mode = false;
                            self.paused = false;
                            self.elapsed_ticks = u64::from(secs) * 60;
                            self.displayed_secs = u64::from(secs);
                            self.error_flash_ticks = 0;
                            self.toast_kind = ToastKind::None;
                            self.toast_ticks = 0;
                            self.victory_info = None;
                            self.screen = Screen::Gameplay;
                            self.visual_dirty = true;
                            self.audio_haptics.push_sfx(SfxCue::Input);
                            self.audio_haptics.push_input_tap();
                        }
                    } else if diff == Difficulty::Endless {
                        if self.save.progress.is_endless_unlocked() {
                            let next_idx =
                                self.save.progress.next_uncleared_index(Difficulty::Endless);
                            self.load_new_puzzle(Difficulty::Endless, next_idx);
                            self.audio_haptics.push_sfx(SfxCue::Input);
                            self.audio_haptics.push_input_tap();
                        }
                    } else {
                        let next_idx = self.save.progress.next_uncleared_index(diff);
                        self.load_new_puzzle(diff, next_idx);
                        self.audio_haptics.push_sfx(SfxCue::Input);
                        self.audio_haptics.push_input_tap();
                    }
                }
                _ => {}
            },
            Screen::HowToPlay => {
                if action == UiAction::NavigateBack {
                    self.screen = Screen::MainMenu;
                    self.visual_dirty = true;
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                }
            }
            Screen::Settings => match action {
                UiAction::ToggleAudio => {
                    self.save.settings.audio_enabled = !self.save.settings.audio_enabled;
                    self.audio_haptics.mark_mute_dirty();
                    if self.save.settings.audio_enabled {
                        self.audio_haptics.push_sfx(SfxCue::Input);
                    }
                    self.audio_haptics.push_input_tap();
                    self.visual_dirty = true;
                    self.encode_pending_save();
                }
                UiAction::ToggleHaptics => {
                    self.save.settings.haptics_enabled = !self.save.settings.haptics_enabled;
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    if self.save.settings.haptics_enabled {
                        self.audio_haptics.push_input_tap();
                    }
                    self.visual_dirty = true;
                    self.encode_pending_save();
                }
                UiAction::SetTheme(theme) => {
                    self.save.settings.theme = theme;
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                    self.visual_dirty = true;
                    self.encode_pending_save();
                }
                UiAction::TogglePureClassic => {
                    self.save.settings.pure_classic = !self.save.settings.pure_classic;
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                    self.visual_dirty = true;
                    self.encode_pending_save();
                }
                UiAction::TogglePureClassicInfo => {
                    self.pure_classic_info_open = !self.pure_classic_info_open;
                    if self.pure_classic_info_open {
                        self.toast_kind = ToastKind::None;
                        self.toast_ticks = 0;
                    }
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                    self.visual_dirty = true;
                }
                UiAction::DismissPureClassicInfo => {
                    if self.pure_classic_info_open {
                        self.pure_classic_info_open = false;
                        self.audio_haptics.push_sfx(SfxCue::Input);
                        self.audio_haptics.push_input_tap();
                        self.visual_dirty = true;
                    }
                }
                UiAction::SettingsLeaderboard => {
                    self.pure_classic_info_open = false;
                    self.services.on_show_leaderboard();
                    self.toast_kind = ToastKind::Info("OPENING LEADERBOARDS...");
                    self.toast_ticks = TOAST_TICKS;
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                    self.visual_dirty = true;
                }
                UiAction::SettingsAchievements => {
                    self.pure_classic_info_open = false;
                    self.services.on_show_achievements();
                    self.toast_kind = ToastKind::Info("OPENING ACHIEVEMENTS...");
                    self.toast_ticks = TOAST_TICKS;
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                    self.visual_dirty = true;
                }
                UiAction::SettingsWatchAd => {
                    self.pure_classic_info_open = false;
                    self.services.on_watch_ad_requested();
                    self.toast_kind = ToastKind::Info("LOADING SUPPORT AD...");
                    self.toast_ticks = TOAST_TICKS;
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                    self.visual_dirty = true;
                }
                UiAction::NavigateBack => {
                    self.pure_classic_info_open = false;
                    self.toast_kind = ToastKind::None;
                    self.toast_ticks = 0;
                    self.screen = Screen::MainMenu;
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                    self.visual_dirty = true;
                }
                _ => {}
            },
            Screen::Victory => match action {
                UiAction::VictoryNext => {
                    let info = self.victory_info.unwrap_or_default();
                    let diff = info.difficulty;
                    let next_idx = if diff == Difficulty::Endless {
                        usize::from(info.puzzle_index).saturating_add(1)
                    } else {
                        let cleared = self.save.progress.cleared_count(diff) as usize;
                        if cleared >= PUZZLES_PER_DIFFICULTY {
                            (info.puzzle_index as usize + 1) % PUZZLES_PER_DIFFICULTY
                        } else {
                            self.save.progress.next_uncleared_index(diff)
                        }
                    };
                    self.load_new_puzzle(diff, next_idx);
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                }
                UiAction::VictoryMenu => {
                    self.victory_info = None;
                    self.toast_kind = ToastKind::None;
                    self.toast_ticks = 0;
                    self.screen = Screen::MainMenu;
                    self.audio_haptics.push_sfx(SfxCue::Input);
                    self.audio_haptics.push_input_tap();
                    self.visual_dirty = true;
                }
                _ => {}
            },
            Screen::Gameplay => {
                if self.paused
                    && !matches!(
                        action,
                        UiAction::Pause
                            | UiAction::PauseResume
                            | UiAction::PauseMainMenu
                            | UiAction::Back
                    )
                {
                    return;
                }
                match action {
                    UiAction::Pause => {
                        self.paused = !self.paused;
                        if self.paused {
                            self.toast_kind = ToastKind::Paused;
                            self.toast_ticks = TOAST_TICKS;
                            self.encode_pending_save();
                        } else {
                            self.toast_kind = ToastKind::None;
                            self.toast_ticks = 0;
                        }
                        self.audio_haptics.push_sfx(SfxCue::Input);
                        self.audio_haptics.push_input_tap();
                        self.visual_dirty = true;
                    }
                    UiAction::PauseResume => {
                        self.paused = false;
                        self.toast_kind = ToastKind::None;
                        self.toast_ticks = 0;
                        self.audio_haptics.push_sfx(SfxCue::Input);
                        self.audio_haptics.push_input_tap();
                        self.visual_dirty = true;
                    }
                    UiAction::SelectCell(idx) => {
                        if idx < self.session.board.cell_count() {
                            self.selected_cell = Some(idx);
                            self.audio_haptics.push_sfx(SfxCue::Input);
                            self.audio_haptics.push_input_tap();
                            self.visual_dirty = true;
                        }
                    }
                    UiAction::ToggleNotes => {
                        self.notes_mode = !self.notes_mode;
                        self.audio_haptics.push_sfx(SfxCue::Input);
                        self.audio_haptics.push_input_tap();
                        self.visual_dirty = true;
                    }
                    UiAction::PressDigit(digit) => {
                        if let Some(idx) = self.selected_cell {
                            let changed = if self.notes_mode {
                                self.session.toggle_note(idx, digit)
                            } else {
                                self.session.set_digit(idx, digit)
                            };
                            if changed {
                                self.audio_haptics.push_sfx(SfxCue::Input);
                                self.audio_haptics.push_input_tap();
                                self.visual_dirty = true;
                                self.encode_pending_save();
                            }
                        }
                    }
                    UiAction::Erase => {
                        if let Some(idx) = self.selected_cell
                            && self.session.erase_cell(idx)
                        {
                            self.audio_haptics.push_sfx(SfxCue::Input);
                            self.audio_haptics.push_input_tap();
                            self.visual_dirty = true;
                            self.encode_pending_save();
                        }
                    }
                    UiAction::Undo => {
                        if self.session.undo() {
                            self.audio_haptics.push_sfx(SfxCue::Input);
                            self.audio_haptics.push_input_tap();
                            self.visual_dirty = true;
                            self.encode_pending_save();
                        }
                    }
                    UiAction::Check => {
                        match self.session.check() {
                            CheckResult::Errors { wrong_count } => {
                                self.error_flash_ticks = ERROR_FLASH_TICKS;
                                self.toast_kind = ToastKind::Errors(wrong_count);
                                self.toast_ticks = TOAST_TICKS;
                                self.audio_haptics.push_sfx(SfxCue::CheckError);
                                self.audio_haptics.push_error_double_pulse();
                                self.encode_pending_save();
                            }
                            CheckResult::ValidIncomplete => {
                                self.error_flash_ticks = 0;
                                self.toast_kind = ToastKind::ValidIncomplete;
                                self.toast_ticks = TOAST_TICKS;
                                self.audio_haptics.push_sfx(SfxCue::Input);
                                self.audio_haptics.push_input_tap();
                                self.encode_pending_save();
                            }
                            CheckResult::Won => {
                                let diff = self.session.board.difficulty;
                                let idx = self.session.board.puzzle_index;
                                let checks = self.session.board.check_count;
                                let secs = self.displayed_secs as u32;
                                let mut info =
                                    self.save.progress.record_win(diff, idx, secs, checks);
                                if diff == Difficulty::Endless {
                                    let seed = endless_seed(u32::from(idx));
                                    info.endless_state_hash = Some(compute_endless_state_hash(
                                        seed,
                                        &self.session.board.cells,
                                        checks,
                                        secs,
                                    ));
                                }
                                self.save.clear_slot(diff);
                                self.services.on_puzzle_won(
                                    &info,
                                    &self.save.progress,
                                    &self.session.board.cells,
                                );
                                self.victory_info = Some(info);
                                self.error_flash_ticks = 0;
                                self.toast_kind = ToastKind::None;
                                self.toast_ticks = 0;
                                self.screen = Screen::Victory;
                                self.audio_haptics.push_sfx(SfxCue::Win);
                                self.audio_haptics.push_input_tap();
                                self.encode_pending_save();
                            }
                        }
                        self.visual_dirty = true;
                    }
                    UiAction::Back | UiAction::PauseMainMenu => {
                        self.encode_pending_save();
                        self.paused = false;
                        self.toast_kind = ToastKind::None;
                        self.toast_ticks = 0;
                        self.screen = Screen::MainMenu;
                        self.audio_haptics.push_sfx(SfxCue::Input);
                        self.audio_haptics.push_input_tap();
                        self.visual_dirty = true;
                    }
                    _ => {}
                }
            }
        }
    }

    /// Advances 60 Hz timer, error flash decay, and toast countdown.
    pub fn tick(&mut self) {
        if self.screen == Screen::Gameplay && !self.paused && !self.session.board.solved {
            self.elapsed_ticks = self.elapsed_ticks.saturating_add(1);
            let secs = self.elapsed_ticks / 60;
            if secs != self.displayed_secs {
                self.displayed_secs = secs;
                self.visual_dirty = true;
            }
        }
        if self.error_flash_ticks > 0 {
            self.error_flash_ticks -= 1;
            if self.error_flash_ticks == 0 {
                self.session.board.clear_error_flags();
                self.visual_dirty = true;
            }
        }
        if self.toast_ticks > 0 {
            self.toast_ticks -= 1;
            if self.toast_ticks == 0 {
                self.toast_kind = ToastKind::None;
                self.visual_dirty = true;
            }
        }
        self.audio_haptics.tick();
    }

    fn to_snapshot(&self) -> GameplaySnapshot {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let count = self.session.board.cell_count();
        for i in 0..count {
            hash ^= u64::from(self.session.board.cells[i]);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
            hash ^= u64::from(self.session.board.notes[i]);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        let screen_id = match self.screen {
            Screen::MainMenu => 0,
            Screen::DifficultySelect {
                continue_only: false,
            } => 1,
            Screen::DifficultySelect {
                continue_only: true,
            } => 2,
            Screen::Gameplay => 3,
            Screen::Victory => 4,
            Screen::HowToPlay => 5,
            Screen::Settings => 6,
        };
        GameplaySnapshot {
            screen: screen_id,
            theme: self.save.settings.theme as u8,
            pure_classic: self.save.settings.pure_classic,
            difficulty: self.session.board.difficulty as u8,
            puzzle_index: self.session.board.puzzle_index,
            selected_cell: self.selected_cell.map(|i| i as u8),
            notes_mode: self.notes_mode,
            paused: self.paused,
            check_count: self.session.board.check_count,
            solved: self.session.board.solved,
            cleared_total: self.save.progress.total_fixed_cleared(),
            touches_handled: self.touches_handled,
            board_hash: hash,
        }
    }
}

/// Maps logical canvas touch `(x, y)` to a [`UiAction`] for any active [`Screen`].
pub fn hit_test_screen(
    screen: Screen,
    save: &SaveData,
    difficulty: Difficulty,
    paused: bool,
    x: f32,
    y: f32,
) -> Option<UiAction> {
    match screen {
        Screen::MainMenu => {
            if main_menu_btn_rect(0).contains(x, y) && save.has_any_in_progress() {
                return Some(UiAction::MenuContinue);
            }
            if main_menu_btn_rect(1).contains(x, y) {
                return Some(UiAction::MenuPlayNew);
            }
            if main_menu_btn_rect(2).contains(x, y) {
                return Some(UiAction::MenuHowTo);
            }
            if main_menu_btn_rect(3).contains(x, y) {
                return Some(UiAction::MenuSettings);
            }
            None
        }
        Screen::DifficultySelect { continue_only } => {
            let tiers = [
                Difficulty::Easy,
                Difficulty::Normal,
                Difficulty::Hard,
                Difficulty::Endless,
            ];
            for (idx, diff) in tiers.iter().enumerate() {
                if diff_btn_rect(idx).contains(x, y) {
                    let enabled = if continue_only {
                        save.slot_in_progress(*diff)
                    } else if *diff == Difficulty::Endless {
                        save.progress.is_endless_unlocked()
                    } else {
                        true
                    };
                    if enabled {
                        return Some(UiAction::SelectDifficulty(*diff));
                    }
                    return None;
                }
            }
            if MENU_BACK_RECT.contains(x, y) {
                return Some(UiAction::NavigateBack);
            }
            None
        }
        Screen::HowToPlay => {
            if MENU_BACK_RECT.contains(x, y) {
                Some(UiAction::NavigateBack)
            } else {
                None
            }
        }
        Screen::Settings => {
            if settings_btn_rect(0).contains(x, y) {
                return Some(UiAction::ToggleAudio);
            }
            if settings_btn_rect(1).contains(x, y) {
                return Some(UiAction::ToggleHaptics);
            }
            for i in 0..3 {
                if theme_chip_rect(i).contains(x, y) {
                    return Some(UiAction::SetTheme(ThemeId::from_u8(i as u8)));
                }
            }
            if settings_btn_rect(2).contains(x, y) {
                return Some(UiAction::TogglePureClassic);
            }
            if PURE_CLASSIC_INFO_RECT.contains(x, y) {
                return Some(UiAction::TogglePureClassicInfo);
            }
            if PURE_CLASSIC_POPUP_RECT.contains(x, y) {
                return Some(UiAction::DismissPureClassicInfo);
            }
            if settings_btn_rect(3).contains(x, y) {
                return Some(UiAction::SettingsLeaderboard);
            }
            if settings_btn_rect(4).contains(x, y) {
                return Some(UiAction::SettingsAchievements);
            }
            if settings_btn_rect(5).contains(x, y) {
                return Some(UiAction::SettingsWatchAd);
            }
            if SETTINGS_BACK_RECT.contains(x, y) {
                return Some(UiAction::NavigateBack);
            }
            None
        }
        Screen::Victory => {
            if VICTORY_NEXT_RECT.contains(x, y) {
                return Some(UiAction::VictoryNext);
            }
            if VICTORY_MENU_RECT.contains(x, y) {
                return Some(UiAction::VictoryMenu);
            }
            None
        }
        Screen::Gameplay => hit_test(difficulty, paused, x, y),
    }
}

/// Maps logical canvas touch `(x, y)` on `Screen::Gameplay` to a [`UiAction`].
pub fn hit_test(difficulty: Difficulty, paused: bool, x: f32, y: f32) -> Option<UiAction> {
    if PAUSE_RECT.contains(x, y) {
        return Some(UiAction::Pause);
    }
    if BACK_RECT.contains(x, y) {
        return Some(UiAction::Back);
    }
    if paused {
        if PAUSE_RESUME_RECT.contains(x, y) {
            return Some(UiAction::PauseResume);
        }
        if PAUSE_MENU_RECT.contains(x, y) {
            return Some(UiAction::PauseMainMenu);
        }
        return None;
    }

    if (GRID_LEFT..GRID_LEFT + GRID_SIDE).contains(&x)
        && (GRID_TOP..GRID_TOP + GRID_SIDE).contains(&y)
    {
        let size = difficulty.grid_size();
        let cell_side = GRID_SIDE / size as f32;
        let col = (((x - GRID_LEFT) / cell_side) as usize).min(size - 1);
        let row = (((y - GRID_TOP) / cell_side) as usize).min(size - 1);
        return Some(UiAction::SelectCell(row * size + col));
    }

    if CHECK_RECT.contains(x, y) {
        return Some(UiAction::Check);
    }
    if UNDO_RECT.contains(x, y) {
        return Some(UiAction::Undo);
    }
    if ERASE_RECT.contains(x, y) {
        return Some(UiAction::Erase);
    }
    if NOTES_RECT.contains(x, y) {
        return Some(UiAction::ToggleNotes);
    }

    for digit in 1..=difficulty.max_digit() {
        if let Some(rect) = numpad_rect(difficulty, digit)
            && rect.contains(x, y)
        {
            return Some(UiAction::PressDigit(digit));
        }
    }
    None
}

fn populate_demo_state(state: &mut GameplayState) {
    let count = state.session.board.cell_count();
    let mut editable = [0usize; 4];
    let mut found = 0usize;
    for i in 0..count {
        if !state.session.board.is_given(i) {
            editable[found] = i;
            found += 1;
            if found == editable.len() {
                break;
            }
        }
    }
    if found >= 4 {
        let right_digit = state.session.board.solution[editable[0]];
        let _ = state.session.set_digit(editable[0], right_digit);

        let max_d = state.session.board.max_digit();
        let wrong_digit = if state.session.board.solution[editable[1]] == max_d {
            1
        } else {
            state.session.board.solution[editable[1]] + 1
        };
        let _ = state.session.set_digit(editable[1], wrong_digit);
        let _ = state.session.check();
        state.error_flash_ticks = ERROR_FLASH_TICKS;
        state.toast_kind = ToastKind::Errors(1);
        state.toast_ticks = TOAST_TICKS;

        let _ = state.session.toggle_note(editable[2], 1);
        let _ = state.session.toggle_note(editable[2], 3);
        let _ = state.session.toggle_note(editable[2], 5);

        state.selected_cell = Some(editable[3]);
        state.notes_mode = true;
        state.visual_dirty = true;
    }
}

/// Idempotent initialization attaching [`GameplayState`] and spawning [`AllViewEntities`] once.
pub fn initialize_gameplay(app: &mut GameApp) {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return;
    };
    let already_init = app
        .world()
        .world()
        .get::<&GameplayState>(dir_entity)
        .is_ok();
    if already_init {
        return;
    }

    let difficulty = if app.find_named("mode_easy").is_some() {
        Difficulty::Easy
    } else if app.find_named("mode_hard").is_some() {
        Difficulty::Hard
    } else {
        Difficulty::Normal
    };

    let mut state = GameplayState::new(difficulty, 0);
    if app.find_named("start_gameplay").is_some() || app.find_named("demo_notes").is_some() {
        state.screen = Screen::Gameplay;
    }
    if app.find_named("theme_dark").is_some() {
        state.save.settings.theme = ThemeId::DarkMinimal;
    } else if app.find_named("theme_paper").is_some() {
        state.save.settings.theme = ThemeId::ClassicPaper;
    }
    if app.find_named("pure_classic").is_some() {
        state.save.settings.pure_classic = true;
    }
    if app.find_named("demo_notes").is_some() {
        populate_demo_state(&mut state);
    }

    let entities = AllViewEntities::spawn_all(app);
    entities.sync(
        app,
        AppViewState {
            screen: state.screen,
            save: &state.save,
            board: &state.session.board,
            selected_cell: state.selected_cell,
            notes_mode: state.notes_mode,
            paused: state.paused,
            elapsed_secs: state.displayed_secs,
            toast_kind: state.toast_kind,
            victory_info: state.victory_info,
            pure_classic_info_open: state.pure_classic_info_open,
        },
    );
    state.visual_dirty = false;
    state.entities = Some(entities);

    let snap = state.to_snapshot();
    let _ = app
        .world_mut()
        .world_mut()
        .insert(dir_entity, (state, snap));
    flush_gameplay_audio(app);
}

/// Ingests logical canvas touches (`TouchPhase::Down`) across all screens.
pub fn process_gameplay_input(app: &mut GameApp) {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return;
    };
    if app.touch_events().is_empty() {
        return;
    }

    let (mut screen, save, mut diff, mut paused) = {
        let world = app.world().world();
        let Ok(state) = world.get::<&GameplayState>(dir_entity) else {
            return;
        };
        (
            state.screen,
            state.save,
            state.session.board.difficulty,
            state.paused,
        )
    };

    let mut actions = [None; 16];
    let mut action_count = 0usize;

    for ev in app.touch_events().iter().take(16) {
        if ev.phase == TouchPhase::Down
            && let Some(action) = hit_test_screen(screen, &save, diff, paused, ev.x, ev.y)
        {
            match action {
                UiAction::Pause => paused = !paused,
                UiAction::PauseResume => paused = false,
                UiAction::MenuContinue => {
                    screen = Screen::DifficultySelect {
                        continue_only: true,
                    };
                }
                UiAction::MenuPlayNew => {
                    screen = Screen::DifficultySelect {
                        continue_only: false,
                    };
                }
                UiAction::MenuHowTo => screen = Screen::HowToPlay,
                UiAction::MenuSettings => screen = Screen::Settings,
                UiAction::NavigateBack
                | UiAction::Back
                | UiAction::PauseMainMenu
                | UiAction::VictoryMenu => {
                    screen = Screen::MainMenu;
                    paused = false;
                }
                UiAction::SelectDifficulty(d) => {
                    diff = d;
                    screen = Screen::Gameplay;
                    paused = false;
                }
                _ => {}
            }
            actions[action_count] = Some(action);
            action_count += 1;
        }
    }

    if action_count == 0 {
        return;
    }

    if let Ok(mut state) = app
        .world_mut()
        .world_mut()
        .get::<&mut GameplayState>(dir_entity)
    {
        for action in actions[..action_count].iter().flatten() {
            state.touches_handled = state.touches_handled.saturating_add(1);
            state.apply_action(*action);
        }
    }
}

/// Advances elapsed timer, temporary error highlight flash, and toast decay.
pub fn tick_gameplay_timers(app: &mut GameApp) {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return;
    };
    if let Ok(mut state) = app
        .world_mut()
        .world_mut()
        .get::<&mut GameplayState>(dir_entity)
    {
        state.tick();
    }
}

/// Synchronizes ECS visual components only when `visual_dirty` is set (zero allocations).
pub fn sync_gameplay_render(app: &mut GameApp) {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return;
    };
    let dirty_payload = {
        let world = app.world_mut();
        let Ok(mut state) = world.world_mut().get::<&mut GameplayState>(dir_entity) else {
            return;
        };
        if !state.visual_dirty {
            return;
        }
        state.visual_dirty = false;
        state.entities.map(|entities| {
            (
                entities,
                state.screen,
                state.save,
                state.session.board,
                state.selected_cell,
                state.notes_mode,
                state.paused,
                state.displayed_secs,
                state.toast_kind,
                state.victory_info,
                state.pure_classic_info_open,
                state.to_snapshot(),
            )
        })
    };

    if let Some((
        entities,
        screen,
        save,
        board,
        selected_cell,
        notes_mode,
        paused,
        displayed_secs,
        toast_kind,
        victory_info,
        pure_classic_info_open,
        snapshot,
    )) = dirty_payload
    {
        entities.sync(
            app,
            AppViewState {
                screen,
                save: &save,
                board: &board,
                selected_cell,
                notes_mode,
                paused,
                elapsed_secs: displayed_secs,
                toast_kind,
                victory_info,
                pure_classic_info_open,
            },
        );
        if let Ok(mut snap) = app
            .world_mut()
            .world_mut()
            .get::<&mut GameplaySnapshot>(dir_entity)
        {
            *snap = snapshot;
        }
    }
}

/// Invoked on Android `FocusLost`/`Pause`/`Stop`: pauses timer, hides grid, and prepares auto-save.
pub fn on_focus_lost(app: &mut GameApp) {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return;
    };
    if let Ok(mut state) = app
        .world_mut()
        .world_mut()
        .get::<&mut GameplayState>(dir_entity)
    {
        state.handle_focus_lost();
    }
    sync_gameplay_render(app);
}

/// Invoked on Android `BackPress`: returns `false` when already at `MainMenu` (caller exits home).
pub fn on_back_press(app: &mut GameApp) -> bool {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return false;
    };
    let handled = if let Ok(mut state) = app
        .world_mut()
        .world_mut()
        .get::<&mut GameplayState>(dir_entity)
    {
        state.handle_back_press()
    } else {
        false
    };
    if handled {
        sync_gameplay_render(app);
    }
    handled
}

/// Copies pending encoded `save_v1.bin` bytes into `out` if dirty, clearing the dirty flag.
pub fn take_pending_save(app: &mut GameApp, out: &mut [u8; SAVE_MAX_BYTES]) -> Option<usize> {
    let dir_entity = app.find_named("director").and_then(|id| app.entity(id))?;
    let mut state = app
        .world_mut()
        .world_mut()
        .get::<&mut GameplayState>(dir_entity)
        .ok()?;
    if !state.save_dirty || state.pending_save_len == 0 {
        return None;
    }
    let len = state.pending_save_len;
    out[..len].copy_from_slice(&state.pending_save_buf[..len]);
    state.save_dirty = false;
    Some(len)
}

/// Applies loaded `save_v1.bin` bytes into the live `GameplayState` and refreshes visuals.
pub fn apply_loaded_save(app: &mut GameApp, bytes: &[u8]) -> bool {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return false;
    };
    let applied = if let Ok(mut state) = app
        .world_mut()
        .world_mut()
        .get::<&mut GameplayState>(dir_entity)
    {
        state.apply_save_bytes(bytes)
    } else {
        false
    };
    if applied {
        sync_gameplay_render(app);
        flush_gameplay_audio(app);
    }
    applied
}

/// Drains pending SFX cues and mute toggles to `AudioHandle` with zero heap allocation.
pub fn flush_gameplay_audio(app: &mut GameApp) {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return;
    };
    let mut cue_buf = [SfxCue::Input; 8];
    let (mute_dirty, cue_len, theme, audio_enabled) = {
        let Ok(mut state) = app
            .world_mut()
            .world_mut()
            .get::<&mut GameplayState>(dir_entity)
        else {
            return;
        };
        let mute_dirty = state.audio_haptics.take_mute_dirty();
        let cue_len = state.audio_haptics.drain_sfx(&mut cue_buf);
        (
            mute_dirty,
            cue_len,
            state.save.settings.theme,
            state.save.settings.audio_enabled,
        )
    };

    if mute_dirty {
        audio::sync_sfx_mute(app, audio_enabled);
    }
    if cue_len > 0 {
        audio::dispatch_sfx(app, &cue_buf[..cue_len], theme, audio_enabled);
    }
}

/// Drains pending hardware haptic cues into `out` with zero heap allocation.
pub fn take_pending_haptics(app: &mut GameApp, out: &mut [HapticCue; 8]) -> usize {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return 0;
    };
    let Ok(mut state) = app
        .world_mut()
        .world_mut()
        .get::<&mut GameplayState>(dir_entity)
    else {
        return 0;
    };
    let count = state.audio_haptics.drain_haptics(out);
    if state.save.settings.haptics_enabled {
        count
    } else {
        0
    }
}

/// Queues startup UMP consent check and Play Games v2 sign-in once.
pub fn on_services_startup(app: &mut GameApp) {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return;
    };
    if let Ok(mut state) = app
        .world_mut()
        .world_mut()
        .get::<&mut GameplayState>(dir_entity)
    {
        state.services.queue_startup();
    }
}

/// Drains pending Play Games / AdMob commands into `out` with zero heap allocation.
pub fn take_pending_services(
    app: &mut GameApp,
    out: &mut [ServiceCommand; SERVICE_QUEUE_CAP],
) -> usize {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return 0;
    };
    let Ok(mut state) = app
        .world_mut()
        .world_mut()
        .get::<&mut GameplayState>(dir_entity)
    else {
        return 0;
    };
    state.services.drain(out)
}

/// Forwards UMP consent status into [`ServiceQueue`] (gating ad preloads).
pub fn on_consent_reply(app: &mut GameApp, can_request_ads: bool) {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return;
    };
    if let Ok(mut state) = app
        .world_mut()
        .world_mut()
        .get::<&mut GameplayState>(dir_entity)
    {
        state.services.on_consent_status(can_request_ads);
    }
}

/// Forwards Play Games v2 sign-in status into [`ServiceQueue`].
pub fn on_auth_reply(app: &mut GameApp, signed_in: bool) {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return;
    };
    if let Ok(mut state) = app
        .world_mut()
        .world_mut()
        .get::<&mut GameplayState>(dir_entity)
    {
        state.services.on_auth_result(signed_in);
    }
}

/// Forwards typed `AdReply` events into [`ServiceQueue`] (and shows thanks toast on Settings Watch Ad).
pub fn on_ad_reply(app: &mut GameApp, reply: &AdReply) {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return;
    };
    if let Ok(mut state) = app
        .world_mut()
        .world_mut()
        .get::<&mut GameplayState>(dir_entity)
    {
        match reply {
            AdReply::Loaded { kind, .. } => {
                let is_rewarded = kind == "rewarded";
                let allow_watch = state.screen == Screen::Settings;
                state.services.on_ad_loaded(is_rewarded, allow_watch);
            }
            AdReply::Dismissed { kind, .. } => {
                state.services.on_ad_dismissed(kind == "rewarded");
            }
            AdReply::Rewarded { .. } => {
                state.services.on_ad_dismissed(true);
                if state.screen == Screen::Settings {
                    state.toast_kind = ToastKind::Info("THANKS FOR SUPPORTING!");
                    state.toast_ticks = TOAST_TICKS;
                    state.visual_dirty = true;
                }
            }
            AdReply::LoadError { kind, .. } | AdReply::ShowError { kind, .. } => {
                let is_rewarded = kind == "rewarded";
                state.services.on_ad_error(is_rewarded);
                if is_rewarded && state.screen == Screen::Settings {
                    state.toast_kind = ToastKind::Info("AD UNAVAILABLE OFFLINE");
                    state.toast_ticks = TOAST_TICKS;
                    state.visual_dirty = true;
                }
            }
            AdReply::Shown { .. }
            | AdReply::Initialized
            | AdReply::InitError { .. }
            | AdReply::Unknown => {}
        }
    }
    sync_gameplay_render(app);
}
