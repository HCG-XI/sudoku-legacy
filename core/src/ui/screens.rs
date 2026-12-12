//! Screen touch hit-testing, gameplay input state machine, and MindPalace fixed systems.

use mp_runtime::prelude::*;
use serde::{Deserialize, Serialize};

use crate::game::{CheckResult, Difficulty, PuzzleSession, load_board};
use crate::ui::grid_view::{
    BACK_RECT, CHECK_RECT, ERASE_RECT, GRID_LEFT, GRID_SIDE, GRID_TOP, GridViewEntities,
    GridViewState, NOTES_RECT, PAUSE_RECT, ToastKind, UNDO_RECT, numpad_rect,
};

/// Duration of temporary error highlight flash after manual `Check` (`1.5s` at `60 Hz`).
pub const ERROR_FLASH_TICKS: u16 = 90;

/// Duration of non-blocking toast messages (`2.5s` at `60 Hz`).
pub const TOAST_TICKS: u16 = 150;

/// Interactive actions produced by touch hit-testing on the gameplay screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    SelectCell(usize),
    PressDigit(u8),
    Check,
    Back,
    Pause,
    Undo,
    Erase,
    ToggleNotes,
}

/// Serializable snapshot component mirroring [`GameplayState`] for deterministic `mp sim` hashes.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameplaySnapshot {
    pub difficulty: u8,
    pub puzzle_index: u16,
    pub selected_cell: Option<u8>,
    pub notes_mode: bool,
    pub paused: bool,
    pub check_count: u32,
    pub solved: bool,
    pub touches_handled: u32,
    pub board_hash: u64,
}

/// Runtime gameplay state attached to the `"director"` entity (non-allocating).
#[derive(Clone, Debug)]
pub struct GameplayState {
    pub session: PuzzleSession,
    pub selected_cell: Option<usize>,
    pub notes_mode: bool,
    pub paused: bool,
    pub elapsed_ticks: u64,
    pub error_flash_ticks: u16,
    pub toast_ticks: u16,
    pub toast_kind: ToastKind,
    pub entities: Option<GridViewEntities>,
    pub visual_dirty: bool,
    pub displayed_secs: u64,
    pub touches_handled: u32,
}

impl GameplayState {
    /// Creates a new gameplay state for `difficulty` and `puzzle_index`.
    pub fn new(difficulty: Difficulty, puzzle_index: usize) -> Self {
        let board = load_board(difficulty, puzzle_index).expect("valid built-in puzzle");
        Self {
            session: PuzzleSession::new(board),
            selected_cell: None,
            notes_mode: false,
            paused: false,
            elapsed_ticks: 0,
            error_flash_ticks: 0,
            toast_ticks: 0,
            toast_kind: ToastKind::None,
            entities: None,
            visual_dirty: true,
            displayed_secs: 0,
            touches_handled: 0,
        }
    }

    /// Applies one decoded [`UiAction`] with zero heap allocation.
    pub fn apply_action(&mut self, action: UiAction) {
        if self.paused && action != UiAction::Pause {
            return;
        }
        match action {
            UiAction::Pause => {
                self.paused = !self.paused;
                if self.paused {
                    self.toast_kind = ToastKind::Paused;
                    self.toast_ticks = TOAST_TICKS;
                } else {
                    self.toast_kind = ToastKind::None;
                    self.toast_ticks = 0;
                }
                self.visual_dirty = true;
            }
            UiAction::SelectCell(idx) => {
                if idx < self.session.board.cell_count() {
                    self.selected_cell = Some(idx);
                    self.visual_dirty = true;
                }
            }
            UiAction::ToggleNotes => {
                self.notes_mode = !self.notes_mode;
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
                        self.visual_dirty = true;
                    }
                }
            }
            UiAction::Erase => {
                if let Some(idx) = self.selected_cell
                    && self.session.erase_cell(idx)
                {
                    self.visual_dirty = true;
                }
            }
            UiAction::Undo => {
                if self.session.undo() {
                    self.visual_dirty = true;
                }
            }
            UiAction::Check => {
                match self.session.check() {
                    CheckResult::Errors { wrong_count } => {
                        self.error_flash_ticks = ERROR_FLASH_TICKS;
                        self.toast_kind = ToastKind::Errors(wrong_count);
                        self.toast_ticks = TOAST_TICKS;
                    }
                    CheckResult::ValidIncomplete => {
                        self.error_flash_ticks = 0;
                        self.toast_kind = ToastKind::ValidIncomplete;
                        self.toast_ticks = TOAST_TICKS;
                    }
                    CheckResult::Won => {
                        self.error_flash_ticks = 0;
                        self.toast_kind = ToastKind::Won;
                        self.toast_ticks = TOAST_TICKS.saturating_mul(2);
                    }
                }
                self.visual_dirty = true;
            }
            UiAction::Back => {
                // Phase 2 preview control: cycle Easy (6x6) / Normal (9x9) / Hard (9x9)
                // until Phase 3 wires full Menu & Difficulty Select navigation.
                let next_diff = match self.session.board.difficulty {
                    Difficulty::Normal => Difficulty::Easy,
                    Difficulty::Easy => Difficulty::Hard,
                    Difficulty::Hard | Difficulty::Endless => Difficulty::Normal,
                };
                if let Ok(board) = load_board(next_diff, 0) {
                    self.session = PuzzleSession::new(board);
                    self.selected_cell = None;
                    self.notes_mode = false;
                    self.paused = false;
                    self.elapsed_ticks = 0;
                    self.displayed_secs = 0;
                    self.error_flash_ticks = 0;
                    self.toast_kind = ToastKind::ModeSwitched(next_diff);
                    self.toast_ticks = TOAST_TICKS;
                    self.visual_dirty = true;
                }
            }
        }
    }

    /// Advances 60 Hz timer, error flash decay, and toast countdown.
    pub fn tick(&mut self) {
        if !self.paused && !self.session.board.solved {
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
        GameplaySnapshot {
            difficulty: self.session.board.difficulty as u8,
            puzzle_index: self.session.board.puzzle_index,
            selected_cell: self.selected_cell.map(|i| i as u8),
            notes_mode: self.notes_mode,
            paused: self.paused,
            check_count: self.session.board.check_count,
            solved: self.session.board.solved,
            touches_handled: self.touches_handled,
            board_hash: hash,
        }
    }
}

/// Maps logical canvas touch `(x, y)` to a [`UiAction`], respecting grid size and pause state.
pub fn hit_test(difficulty: Difficulty, paused: bool, x: f32, y: f32) -> Option<UiAction> {
    if PAUSE_RECT.contains(x, y) {
        return Some(UiAction::Pause);
    }
    if paused {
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
    if BACK_RECT.contains(x, y) {
        return Some(UiAction::Back);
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

/// Idempotent initialization attaching [`GameplayState`] and spawning [`GridViewEntities`] once.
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
    if app.find_named("demo_notes").is_some() {
        populate_demo_state(&mut state);
    }

    let entities = GridViewEntities::spawn_all(app);
    entities.sync(
        app,
        GridViewState {
            board: &state.session.board,
            selected_cell: state.selected_cell,
            notes_mode: state.notes_mode,
            paused: state.paused,
            elapsed_secs: state.displayed_secs,
            toast_kind: state.toast_kind,
        },
    );
    state.visual_dirty = false;
    state.entities = Some(entities);

    let snap = state.to_snapshot();
    let _ = app
        .world_mut()
        .world_mut()
        .insert(dir_entity, (state, snap));
}

/// Ingests logical canvas touches (`TouchPhase::Down`) and updates [`GameplayState`].
pub fn process_gameplay_input(app: &mut GameApp) {
    let Some(dir_entity) = app.find_named("director").and_then(|id| app.entity(id)) else {
        return;
    };
    let touch_len = app.touch_events().len();
    if touch_len == 0 {
        return;
    }

    let (difficulty, paused) = {
        let world = app.world().world();
        let Ok(state) = world.get::<&GameplayState>(dir_entity) else {
            return;
        };
        (state.session.board.difficulty, state.paused)
    };

    // Collect actions on stack array (max 16 touches per tick) with zero heap allocations.
    let mut actions = [None; 16];
    let mut action_count = 0usize;
    let mut current_paused = paused;
    let current_diff = difficulty;

    for ev in app.touch_events().iter().take(16) {
        if ev.phase == TouchPhase::Down
            && let Some(action) = hit_test(current_diff, current_paused, ev.x, ev.y)
        {
            if action == UiAction::Pause {
                current_paused = !current_paused;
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
                state.session.board,
                state.selected_cell,
                state.notes_mode,
                state.paused,
                state.displayed_secs,
                state.toast_kind,
                state.to_snapshot(),
            )
        })
    };

    if let Some((
        entities,
        board,
        selected_cell,
        notes_mode,
        paused,
        displayed_secs,
        toast_kind,
        snapshot,
    )) = dirty_payload
    {
        entities.sync(
            app,
            GridViewState {
                board: &board,
                selected_cell,
                notes_mode,
                paused,
                elapsed_secs: displayed_secs,
                toast_kind,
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
