//! Gameplay rules (manual `Check`, `Notes`, `Erase`, `Undo` ring) and zero-alloc MRV solver.

use mp_runtime::prelude::*;

use super::board::{Board, Difficulty, MAX_CELLS, MAX_DIM};

/// Fixed capacity of the zero-allocation undo ring buffer.
pub const UNDO_CAPACITY: usize = 256;

/// Snapshot of a single editable cell's prior state before a user edit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct UndoEntry {
    pub cell_idx: u8,
    pub prev_value: u8,
    pub prev_notes: u16,
}

/// Fixed-capacity ring buffer storing user edits without heap allocation.
///
/// When full (`len == UNDO_CAPACITY`), pushing a new entry overwrites the oldest entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoRing {
    entries: [UndoEntry; UNDO_CAPACITY],
    head: usize,
    len: usize,
}

impl Default for UndoRing {
    fn default() -> Self {
        Self::new()
    }
}

impl UndoRing {
    /// Creates an empty undo ring buffer.
    pub const fn new() -> Self {
        Self {
            entries: [UndoEntry {
                cell_idx: 0,
                prev_value: 0,
                prev_notes: 0,
            }; UNDO_CAPACITY],
            head: 0,
            len: 0,
        }
    }

    /// Pushes an entry onto the ring buffer, overwriting the oldest entry if full.
    pub fn push(&mut self, entry: UndoEntry) {
        self.entries[self.head] = entry;
        self.head = (self.head + 1) % UNDO_CAPACITY;
        if self.len < UNDO_CAPACITY {
            self.len += 1;
        }
    }

    /// Pops the most recent entry, or `None` if empty.
    pub fn pop(&mut self) -> Option<UndoEntry> {
        if self.len == 0 {
            return None;
        }
        self.head = (self.head + UNDO_CAPACITY - 1) % UNDO_CAPACITY;
        self.len -= 1;
        Some(self.entries[self.head])
    }

    /// Clears all undo history.
    pub fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }

    /// Number of stored undo steps.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` when there are no undo steps stored.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Maximum number of undo steps retained.
    pub const fn capacity(&self) -> usize {
        UNDO_CAPACITY
    }
}

/// Outcome of pressing manual `Check`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckResult {
    /// One or more user-entered cells do not match the unique solution.
    Errors { wrong_count: u8 },
    /// No user-entered cells are wrong, but the grid still has empty cells.
    ValidIncomplete,
    /// All cells are filled and match the unique solution.
    Won,
}

/// Active puzzle session bundling [`Board`] and its [`UndoRing`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PuzzleSession {
    pub board: Board,
    pub undo: UndoRing,
}

impl PuzzleSession {
    /// Creates a fresh session for `board`.
    pub const fn new(board: Board) -> Self {
        Self {
            board,
            undo: UndoRing::new(),
        }
    }

    /// Places `digit` (`1..=max_digit`) into an editable cell.
    ///
    /// Clears any pencil notes and temporary error flag on that cell.
    /// Never validates against `solution` (SPEC: manual `Check` only).
    pub fn set_digit(&mut self, idx: usize, digit: u8) -> bool {
        if self.board.solved
            || idx >= self.board.cell_count()
            || digit == 0
            || digit > self.board.max_digit()
            || self.board.is_given(idx)
        {
            return false;
        }
        let prev_value = self.board.cells[idx];
        let prev_notes = self.board.notes[idx];
        if prev_value == digit && prev_notes == 0 {
            return false;
        }
        self.undo.push(UndoEntry {
            cell_idx: idx as u8,
            prev_value,
            prev_notes,
        });
        self.board.cells[idx] = digit;
        self.board.notes[idx] = 0;
        self.board.error_flags[idx] = false;
        true
    }

    /// Clears a user cell's digit and notes. Returns `false` if no-op or immutable.
    pub fn erase_cell(&mut self, idx: usize) -> bool {
        if self.board.solved || idx >= self.board.cell_count() || self.board.is_given(idx) {
            return false;
        }
        let prev_value = self.board.cells[idx];
        let prev_notes = self.board.notes[idx];
        if prev_value == 0 && prev_notes == 0 {
            return false;
        }
        self.undo.push(UndoEntry {
            cell_idx: idx as u8,
            prev_value,
            prev_notes,
        });
        self.board.cells[idx] = 0;
        self.board.notes[idx] = 0;
        self.board.error_flags[idx] = false;
        true
    }

    /// Toggles pencil note `digit` on an empty editable cell.
    pub fn toggle_note(&mut self, idx: usize, digit: u8) -> bool {
        if self.board.solved
            || idx >= self.board.cell_count()
            || digit == 0
            || digit > self.board.max_digit()
            || self.board.is_given(idx)
            || self.board.cells[idx] != 0
        {
            return false;
        }
        let bit = Board::digit_bit(digit);
        if bit == 0 {
            return false;
        }
        let prev_notes = self.board.notes[idx];
        self.undo.push(UndoEntry {
            cell_idx: idx as u8,
            prev_value: 0,
            prev_notes,
        });
        self.board.notes[idx] ^= bit;
        self.board.error_flags[idx] = false;
        true
    }

    /// Reverts the most recent user edit from the undo ring.
    pub fn undo(&mut self) -> bool {
        if self.board.solved {
            return false;
        }
        let Some(entry) = self.undo.pop() else {
            return false;
        };
        let idx = entry.cell_idx as usize;
        if idx < self.board.cell_count() && !self.board.is_given(idx) {
            self.board.cells[idx] = entry.prev_value;
            self.board.notes[idx] = entry.prev_notes;
            self.board.error_flags[idx] = false;
        }
        true
    }

    /// Runs manual `Check` against `board.solution` without revealing correct digits.
    pub fn check(&mut self) -> CheckResult {
        self.board.check_count = self.board.check_count.saturating_add(1);
        self.board.clear_error_flags();

        let count = self.board.cell_count();
        let mut wrong_count: u8 = 0;
        for i in 0..count {
            if !self.board.is_given(i) {
                let val = self.board.cells[i];
                if val != 0 && val != self.board.solution[i] {
                    self.board.error_flags[i] = true;
                    wrong_count = wrong_count.saturating_add(1);
                }
            }
        }

        if wrong_count > 0 {
            CheckResult::Errors { wrong_count }
        } else if self.board.is_complete() {
            self.board.solved = true;
            CheckResult::Won
        } else {
            CheckResult::ValidIncomplete
        }
    }
}

/// Validates that `grid[..cell_count]` is a complete, constraint-satisfying Sudoku solution.
pub fn is_valid_complete_grid(difficulty: Difficulty, grid: &[u8]) -> bool {
    let size = difficulty.grid_size();
    let count = size * size;
    if grid.len() < count {
        return false;
    }
    let full_mask: u16 = (1u16 << size) - 1;
    let (box_rows, box_cols) = difficulty.box_dims();
    let boxes_per_row = size / box_cols;

    let mut row_masks = [0u16; MAX_DIM];
    let mut col_masks = [0u16; MAX_DIM];
    let mut box_masks = [0u16; MAX_DIM];

    for (idx, &digit) in grid[..count].iter().enumerate() {
        if digit == 0 || digit as usize > size {
            return false;
        }
        let bit = Board::digit_bit(digit);
        let r = idx / size;
        let c = idx % size;
        let b = (r / box_rows) * boxes_per_row + (c / box_cols);
        if (row_masks[r] & bit) != 0 || (col_masks[c] & bit) != 0 || (box_masks[b] & bit) != 0 {
            return false;
        }
        row_masks[r] |= bit;
        col_masks[c] |= bit;
        box_masks[b] |= bit;
    }

    row_masks[..size].iter().all(|&m| m == full_mask)
        && col_masks[..size].iter().all(|&m| m == full_mask)
        && box_masks[..size].iter().all(|&m| m == full_mask)
}

/// Counts solutions for `givens`, stopping early once `limit` solutions are found.
///
/// Returns `0` for invalid inputs or contradictory givens. Performs zero heap allocations.
pub fn count_solutions(difficulty: Difficulty, givens: &[u8], limit: u32) -> u32 {
    if limit == 0 {
        return 0;
    }
    let Some(mut state) = SolverState::from_givens(difficulty, givens) else {
        return 0;
    };
    state.count_solutions_rec(limit)
}

/// Solves `givens` into `out`, returning `true` if at least one solution exists.
///
/// Performs zero heap allocations.
pub fn solve_into(difficulty: Difficulty, givens: &[u8], out: &mut [u8; MAX_CELLS]) -> bool {
    let Some(mut state) = SolverState::from_givens(difficulty, givens) else {
        return false;
    };
    if state.solve_first() {
        *out = state.grid;
        true
    } else {
        false
    }
}

/// Generates a complete valid Sudoku grid deterministically using `rng`.
///
/// Performs zero heap allocations.
pub fn generate_complete_grid(
    difficulty: Difficulty,
    rng: &mut DeterministicRng,
    out: &mut [u8; MAX_CELLS],
) -> bool {
    let mut state = SolverState::empty(difficulty);
    if state.solve_randomized(rng) {
        *out = state.grid;
        true
    } else {
        false
    }
}

struct SolverState {
    size: usize,
    count: usize,
    box_rows: usize,
    box_cols: usize,
    boxes_per_row: usize,
    full_mask: u16,
    grid: [u8; MAX_CELLS],
    row_masks: [u16; MAX_DIM],
    col_masks: [u16; MAX_DIM],
    box_masks: [u16; MAX_DIM],
}

impl SolverState {
    fn empty(difficulty: Difficulty) -> Self {
        let size = difficulty.grid_size();
        let (box_rows, box_cols) = difficulty.box_dims();
        Self {
            size,
            count: size * size,
            box_rows,
            box_cols,
            boxes_per_row: size / box_cols,
            full_mask: (1u16 << size) - 1,
            grid: [0; MAX_CELLS],
            row_masks: [0; MAX_DIM],
            col_masks: [0; MAX_DIM],
            box_masks: [0; MAX_DIM],
        }
    }

    fn from_givens(difficulty: Difficulty, givens: &[u8]) -> Option<Self> {
        let mut state = Self::empty(difficulty);
        if givens.len() < state.count {
            return None;
        }
        for (idx, &digit) in givens[..state.count].iter().enumerate() {
            if digit == 0 {
                continue;
            }
            if digit as usize > state.size {
                return None;
            }
            let bit = Board::digit_bit(digit);
            let r = idx / state.size;
            let c = idx % state.size;
            let b = state.box_index(r, c);
            if (state.row_masks[r] & bit) != 0
                || (state.col_masks[c] & bit) != 0
                || (state.box_masks[b] & bit) != 0
            {
                return None;
            }
            state.grid[idx] = digit;
            state.row_masks[r] |= bit;
            state.col_masks[c] |= bit;
            state.box_masks[b] |= bit;
        }
        Some(state)
    }

    #[inline]
    const fn box_index(&self, row: usize, col: usize) -> usize {
        (row / self.box_rows) * self.boxes_per_row + (col / self.box_cols)
    }

    #[inline]
    fn candidates(&self, idx: usize) -> u16 {
        let r = idx / self.size;
        let c = idx % self.size;
        let b = self.box_index(r, c);
        self.full_mask & !(self.row_masks[r] | self.col_masks[c] | self.box_masks[b])
    }

    /// Selects the empty cell with Minimum Remaining Values.
    /// Returns `Ok(None)` when solved, `Err(())` when an empty cell has 0 candidates.
    fn pick_mrv(&self) -> Result<Option<(usize, u16)>, ()> {
        let mut best_idx = 0usize;
        let mut best_mask = 0u16;
        let mut best_count = u32::MAX;

        for idx in 0..self.count {
            if self.grid[idx] != 0 {
                continue;
            }
            let mask = self.candidates(idx);
            let n = mask.count_ones();
            if n == 0 {
                return Err(());
            }
            if n < best_count {
                best_count = n;
                best_idx = idx;
                best_mask = mask;
                if n == 1 {
                    break;
                }
            }
        }

        if best_count == u32::MAX {
            Ok(None)
        } else {
            Ok(Some((best_idx, best_mask)))
        }
    }

    #[inline]
    fn place(&mut self, idx: usize, digit: u8, bit: u16) {
        let r = idx / self.size;
        let c = idx % self.size;
        let b = self.box_index(r, c);
        self.grid[idx] = digit;
        self.row_masks[r] |= bit;
        self.col_masks[c] |= bit;
        self.box_masks[b] |= bit;
    }

    #[inline]
    fn remove(&mut self, idx: usize, bit: u16) {
        let r = idx / self.size;
        let c = idx % self.size;
        let b = self.box_index(r, c);
        self.grid[idx] = 0;
        self.row_masks[r] &= !bit;
        self.col_masks[c] &= !bit;
        self.box_masks[b] &= !bit;
    }

    fn count_solutions_rec(&mut self, limit: u32) -> u32 {
        let (idx, mut mask) = match self.pick_mrv() {
            Ok(Some(pair)) => pair,
            Ok(None) => return 1,
            Err(()) => return 0,
        };

        let mut total = 0u32;
        while mask != 0 {
            let bit = mask.isolate_lowest_one();
            mask ^= bit;
            let digit = bit.trailing_zeros() as u8 + 1;
            self.place(idx, digit, bit);
            total += self.count_solutions_rec(limit - total);
            self.remove(idx, bit);
            if total >= limit {
                return total;
            }
        }
        total
    }

    fn solve_first(&mut self) -> bool {
        let (idx, mut mask) = match self.pick_mrv() {
            Ok(Some(pair)) => pair,
            Ok(None) => return true,
            Err(()) => return false,
        };

        while mask != 0 {
            let bit = mask.isolate_lowest_one();
            mask ^= bit;
            let digit = bit.trailing_zeros() as u8 + 1;
            self.place(idx, digit, bit);
            if self.solve_first() {
                return true;
            }
            self.remove(idx, bit);
        }
        false
    }

    fn solve_randomized(&mut self, rng: &mut DeterministicRng) -> bool {
        let (idx, mut mask) = match self.pick_mrv() {
            Ok(Some(pair)) => pair,
            Ok(None) => return true,
            Err(()) => return false,
        };

        let mut digits = [0u8; MAX_DIM];
        let mut len = 0usize;
        while mask != 0 {
            let bit = mask.isolate_lowest_one();
            mask ^= bit;
            digits[len] = bit.trailing_zeros() as u8 + 1;
            len += 1;
        }
        // Fisher-Yates shuffle on stack array using DeterministicRng.
        for i in (1..len).rev() {
            let j = rng.next_below((i + 1) as u32) as usize;
            digits.swap(i, j);
        }

        for &digit in &digits[..len] {
            let bit = Board::digit_bit(digit);
            self.place(idx, digit, bit);
            if self.solve_randomized(rng) {
                return true;
            }
            self.remove(idx, bit);
        }
        false
    }
}
