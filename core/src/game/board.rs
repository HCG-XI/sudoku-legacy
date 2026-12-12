//! Fixed-size, zero-allocation Sudoku board representation for 6x6 and 9x9 modes.

/// Maximum number of cells across supported grid sizes (`9 * 9`).
pub const MAX_CELLS: usize = 81;

/// Maximum grid side length (`9`).
pub const MAX_DIM: usize = 9;

/// Supported game difficulty and grid modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum Difficulty {
    Easy = 0,
    #[default]
    Normal = 1,
    Hard = 2,
    Endless = 3,
}

impl Difficulty {
    /// Side length of the square grid (`6` for Easy, `9` for 9x9 modes).
    pub const fn grid_size(self) -> usize {
        match self {
            Self::Easy => 6,
            Self::Normal | Self::Hard | Self::Endless => 9,
        }
    }

    /// Sub-box dimensions `(box_rows, box_cols)` (`(2, 3)` for Easy, `(3, 3)` for 9x9).
    pub const fn box_dims(self) -> (usize, usize) {
        match self {
            Self::Easy => (2, 3),
            Self::Normal | Self::Hard | Self::Endless => (3, 3),
        }
    }

    /// Total number of cells (`36` for Easy, `81` for 9x9 modes).
    pub const fn cell_count(self) -> usize {
        let size = self.grid_size();
        size * size
    }

    /// Highest valid digit (`6` for Easy, `9` for 9x9 modes).
    pub const fn max_digit(self) -> u8 {
        self.grid_size() as u8
    }

    /// Save-slot index in `0..4`.
    pub const fn slot_index(self) -> usize {
        self as usize
    }
}

/// Fixed-capacity Sudoku board state backed solely by stack arrays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Board {
    pub difficulty: Difficulty,
    pub puzzle_index: u16,
    pub givens: [u8; MAX_CELLS],
    pub solution: [u8; MAX_CELLS],
    pub cells: [u8; MAX_CELLS],
    pub notes: [u16; MAX_CELLS],
    pub error_flags: [bool; MAX_CELLS],
    pub check_count: u32,
    pub solved: bool,
}

impl Board {
    /// Creates a new board from fixed-size `givens` and `solution` buffers.
    ///
    /// Cells beyond `difficulty.cell_count()` are zeroed to keep canonical state clean.
    pub fn new(
        difficulty: Difficulty,
        puzzle_index: u16,
        mut givens: [u8; MAX_CELLS],
        mut solution: [u8; MAX_CELLS],
    ) -> Self {
        let count = difficulty.cell_count();
        for i in count..MAX_CELLS {
            givens[i] = 0;
            solution[i] = 0;
        }
        Self {
            difficulty,
            puzzle_index,
            givens,
            solution,
            cells: givens,
            notes: [0; MAX_CELLS],
            error_flags: [false; MAX_CELLS],
            check_count: 0,
            solved: false,
        }
    }

    /// Returns the square side length (`6` or `9`).
    pub const fn grid_size(&self) -> usize {
        self.difficulty.grid_size()
    }

    /// Returns sub-box dimensions `(box_rows, box_cols)`.
    pub const fn box_dims(&self) -> (usize, usize) {
        self.difficulty.box_dims()
    }

    /// Returns active cell count (`36` or `81`).
    pub const fn cell_count(&self) -> usize {
        self.difficulty.cell_count()
    }

    /// Returns maximum valid digit (`6` or `9`).
    pub const fn max_digit(&self) -> u8 {
        self.difficulty.max_digit()
    }

    /// Maps `(row, col)` to flat cell index if within bounds.
    pub const fn cell_index(&self, row: usize, col: usize) -> Option<usize> {
        let size = self.grid_size();
        if row < size && col < size {
            Some(row * size + col)
        } else {
            None
        }
    }

    /// Maps flat cell index to `(row, col)` if within bounds.
    pub const fn row_col(&self, idx: usize) -> Option<(usize, usize)> {
        let size = self.grid_size();
        let count = size * size;
        if idx < count {
            Some((idx / size, idx % size))
        } else {
            None
        }
    }

    /// Computes sub-box index in `0..grid_size` for a valid `(row, col)`.
    pub const fn box_index(&self, row: usize, col: usize) -> usize {
        let size = self.grid_size();
        let (box_rows, box_cols) = self.box_dims();
        let boxes_per_row = size / box_cols;
        (row / box_rows) * boxes_per_row + (col / box_cols)
    }

    /// Returns `true` when `idx` is an immutable given cell.
    pub const fn is_given(&self, idx: usize) -> bool {
        idx < self.cell_count() && self.givens[idx] != 0
    }

    /// Returns the displayed digit (`0` = empty) at `idx`, or `0` if out of bounds.
    pub const fn cell_value(&self, idx: usize) -> u8 {
        if idx < self.cell_count() {
            self.cells[idx]
        } else {
            0
        }
    }

    /// Returns the pencil-note bitmask at `idx`, or `0` if out of bounds.
    pub const fn note_mask(&self, idx: usize) -> u16 {
        if idx < self.cell_count() {
            self.notes[idx]
        } else {
            0
        }
    }

    /// Returns `true` if `digit` is noted in cell `idx`.
    pub const fn has_note(&self, idx: usize, digit: u8) -> bool {
        let bit = Self::digit_bit(digit);
        bit != 0 && (self.note_mask(idx) & bit) != 0
    }

    /// Returns `true` if cell `idx` is currently flagged as wrong from manual `Check`.
    pub const fn is_error_flagged(&self, idx: usize) -> bool {
        idx < self.cell_count() && self.error_flags[idx]
    }

    /// Clears all temporary `Check` error flags.
    pub fn clear_error_flags(&mut self) {
        self.error_flags = [false; MAX_CELLS];
    }

    /// Returns `true` when every active cell (`0..cell_count`) is filled (`!= 0`).
    pub fn is_complete(&self) -> bool {
        let count = self.cell_count();
        self.cells[..count].iter().all(|&v| v != 0)
    }

    /// Returns the bitmask bit (`1 << (digit - 1)`) for `digit` in `1..=9`, or `0`.
    pub const fn digit_bit(digit: u8) -> u16 {
        if digit >= 1 && digit <= 9 {
            1u16 << (digit - 1)
        } else {
            0
        }
    }
}
