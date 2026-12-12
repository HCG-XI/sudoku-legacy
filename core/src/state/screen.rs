//! Application screen enum and victory overlay metadata.

use crate::game::Difficulty;

/// Active screen in the Sudoku Legacy navigation state machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Screen {
    #[default]
    MainMenu,
    DifficultySelect {
        continue_only: bool,
    },
    Gameplay,
    Victory,
    HowToPlay,
    Settings,
}

/// Summary displayed on the Victory overlay after solving a puzzle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct VictoryInfo {
    pub difficulty: Difficulty,
    pub puzzle_index: u16,
    pub elapsed_secs: u32,
    pub check_count: u32,
    pub clean_solve: bool,
    pub streak: u16,
    pub milestone_unlocked: Option<u16>,
    pub difficulty_completed: bool,
    pub endless_just_unlocked: bool,
    pub endless_state_hash: Option<u64>,
}
