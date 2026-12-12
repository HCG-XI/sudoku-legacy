//! Deterministic, zero-allocation core Sudoku logic and puzzle dataset.

pub mod board;
pub mod dataset;
pub mod endless;
pub mod rules;

#[cfg(test)]
mod tests;

pub use board::{Board, Difficulty, MAX_CELLS, MAX_DIM};
pub use dataset::{
    DatasetError, PACK_MAGIC, PACK_SIZE, PACK_V1_BYTES, PACK_VERSION, PUZZLES_PER_DIFFICULTY,
    PuzzleData, load_board, load_builtin_puzzle, load_puzzle_from_bytes,
};
pub use endless::{
    ENDLESS_BASE_SEED, ENDLESS_MAX_CLUES, ENDLESS_MIN_CLUES, EndlessCompletionProof,
    compute_endless_state_hash, endless_seed, generate_endless_board,
    generate_endless_board_from_seed, verify_endless_completion,
};
pub use rules::{
    CheckResult, PuzzleSession, UNDO_CAPACITY, UndoEntry, UndoRing, count_solutions,
    generate_complete_grid, is_valid_complete_grid, solve_into,
};
