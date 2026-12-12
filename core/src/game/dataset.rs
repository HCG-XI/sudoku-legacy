//! Zero-allocation loader for the embedded 300-puzzle binary dataset (`pack_v1.bin`).

use super::board::{Board, Difficulty, MAX_CELLS};

/// 4-byte file magic identifying Sudoku Legacy puzzle packs.
pub const PACK_MAGIC: &[u8; 4] = b"SLPK";

/// Binary format version.
pub const PACK_VERSION: u8 = 1;

/// Fixed number of puzzles per built-in difficulty tier (`Easy`, `Normal`, `Hard`).
pub const PUZZLES_PER_DIFFICULTY: usize = 100;

const HEADER_BYTES: usize = 8;
const EASY_RECORD_BYTES: usize = 36 * 2;
const STD_RECORD_BYTES: usize = 81 * 2;

/// Exact expected byte length of `pack_v1.bin`.
pub const PACK_SIZE: usize = HEADER_BYTES
    + PUZZLES_PER_DIFFICULTY * EASY_RECORD_BYTES
    + PUZZLES_PER_DIFFICULTY * STD_RECORD_BYTES * 2;

/// Embedded 300-puzzle dataset (`100` Easy 6x6 + `100` Normal 9x9 + `100` Hard 9x9).
pub static PACK_V1_BYTES: &[u8] = include_bytes!("../../../assets/puzzles/pack_v1.bin");

/// Errors returned while decoding a puzzle pack record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatasetError {
    InvalidHeader,
    InvalidLength,
    UnsupportedDifficulty,
    IndexOutOfBounds,
    CorruptedRecord,
}

/// Decoded fixed-size puzzle data allocated entirely on the stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PuzzleData {
    pub difficulty: Difficulty,
    pub index: u16,
    pub givens: [u8; MAX_CELLS],
    pub solution: [u8; MAX_CELLS],
}

/// Loads puzzle `index` (`0..100`) for `difficulty` from an arbitrary `pack` slice.
///
/// Performs zero heap allocations.
pub fn load_puzzle_from_bytes(
    pack: &[u8],
    difficulty: Difficulty,
    index: usize,
) -> Result<PuzzleData, DatasetError> {
    if pack.len() < HEADER_BYTES || &pack[0..4] != PACK_MAGIC || pack[4] != PACK_VERSION {
        return Err(DatasetError::InvalidHeader);
    }
    if pack.len() != PACK_SIZE {
        return Err(DatasetError::InvalidLength);
    }
    if index >= PUZZLES_PER_DIFFICULTY {
        return Err(DatasetError::IndexOutOfBounds);
    }

    let (tier_offset, cell_count) = match difficulty {
        Difficulty::Easy => (HEADER_BYTES, 36usize),
        Difficulty::Normal => (
            HEADER_BYTES + PUZZLES_PER_DIFFICULTY * EASY_RECORD_BYTES,
            81usize,
        ),
        Difficulty::Hard => (
            HEADER_BYTES
                + PUZZLES_PER_DIFFICULTY * EASY_RECORD_BYTES
                + PUZZLES_PER_DIFFICULTY * STD_RECORD_BYTES,
            81usize,
        ),
        Difficulty::Endless => return Err(DatasetError::UnsupportedDifficulty),
    };

    let record_start = tier_offset + index * cell_count * 2;
    let givens_slice = &pack[record_start..record_start + cell_count];
    let solution_slice = &pack[record_start + cell_count..record_start + cell_count * 2];

    let max_digit = difficulty.max_digit();
    let mut givens = [0u8; MAX_CELLS];
    let mut solution = [0u8; MAX_CELLS];

    for i in 0..cell_count {
        let g = givens_slice[i];
        let s = solution_slice[i];
        if g > max_digit || s == 0 || s > max_digit || (g != 0 && g != s) {
            return Err(DatasetError::CorruptedRecord);
        }
        givens[i] = g;
        solution[i] = s;
    }

    Ok(PuzzleData {
        difficulty,
        index: index as u16,
        givens,
        solution,
    })
}

/// Loads puzzle `index` (`0..100`) from the built-in `PACK_V1_BYTES` dataset.
///
/// Performs zero heap allocations.
pub fn load_builtin_puzzle(
    difficulty: Difficulty,
    index: usize,
) -> Result<PuzzleData, DatasetError> {
    load_puzzle_from_bytes(PACK_V1_BYTES, difficulty, index)
}

/// Loads a ready-to-play [`Board`] from the built-in `PACK_V1_BYTES` dataset.
///
/// Performs zero heap allocations.
pub fn load_board(difficulty: Difficulty, index: usize) -> Result<Board, DatasetError> {
    let data = load_builtin_puzzle(difficulty, index)?;
    Ok(Board::new(
        data.difficulty,
        data.index,
        data.givens,
        data.solution,
    ))
}
