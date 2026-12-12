//! Persistent progress tracking: 300-bit cleared mask, clean streaks, best times, Endless unlock.

use crate::game::{Difficulty, PUZZLES_PER_DIFFICULTY};
use crate::state::screen::VictoryInfo;

/// Total number of fixed campaign puzzles (`100` Easy + `100` Normal + `100` Hard).
pub const TOTAL_FIXED_PUZZLES: u16 = 300;

/// Stack-only progress metrics persisted inside `save_v1.bin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ProgressStats {
    /// 300-bit cleared bitmask: Easy (`0..100`), Normal (`100..200`), Hard (`200..300`).
    pub cleared_mask: [u64; 5],
    /// Current consecutive error-free (`check_count == 1`) solves per difficulty.
    pub clean_streaks: [u16; 4],
    /// Best consecutive error-free solve streaks per difficulty.
    pub best_clean_streaks: [u16; 4],
    /// Fastest clear time in seconds (`0` = no clear recorded yet) per difficulty.
    pub best_times_secs: [u32; 4],
    /// Total Endless puzzles cleared.
    pub endless_cleared: u32,
}

impl ProgressStats {
    fn bit_coords(difficulty: Difficulty, puzzle_index: u16) -> Option<(usize, u64)> {
        if (puzzle_index as usize) >= PUZZLES_PER_DIFFICULTY {
            return None;
        }
        let tier_base = match difficulty {
            Difficulty::Easy => 0u16,
            Difficulty::Normal => 100u16,
            Difficulty::Hard => 200u16,
            Difficulty::Endless => return None,
        };
        let bit = (tier_base + puzzle_index) as usize;
        Some((bit / 64, 1u64 << (bit % 64)))
    }

    /// Returns `true` if fixed puzzle `(difficulty, puzzle_index)` has been cleared.
    pub fn is_cleared(&self, difficulty: Difficulty, puzzle_index: u16) -> bool {
        let Some((word, mask)) = Self::bit_coords(difficulty, puzzle_index) else {
            return false;
        };
        (self.cleared_mask[word] & mask) != 0
    }

    /// Marks fixed puzzle `(difficulty, puzzle_index)` cleared.
    pub fn set_cleared(&mut self, difficulty: Difficulty, puzzle_index: u16) {
        if let Some((word, mask)) = Self::bit_coords(difficulty, puzzle_index) {
            self.cleared_mask[word] |= mask;
        }
    }

    /// Number of cleared puzzles (`0..=100`) for a fixed difficulty.
    pub fn cleared_count(&self, difficulty: Difficulty) -> u16 {
        match difficulty {
            Difficulty::Endless => self.endless_cleared.min(u16::MAX as u32) as u16,
            Difficulty::Easy | Difficulty::Normal | Difficulty::Hard => {
                let mut count = 0u16;
                for idx in 0..(PUZZLES_PER_DIFFICULTY as u16) {
                    if self.is_cleared(difficulty, idx) {
                        count += 1;
                    }
                }
                count
            }
        }
    }

    /// Total cleared puzzles across Easy + Normal + Hard (`0..=300`).
    pub fn total_fixed_cleared(&self) -> u16 {
        self.cleared_count(Difficulty::Easy)
            + self.cleared_count(Difficulty::Normal)
            + self.cleared_count(Difficulty::Hard)
    }

    /// `Endless` unlocks only once all `300` fixed puzzles are cleared.
    pub fn is_endless_unlocked(&self) -> bool {
        self.total_fixed_cleared() >= TOTAL_FIXED_PUZZLES
    }

    /// Returns the lowest uncleared index (`0..100`) for `difficulty`, or `0` if all cleared.
    pub fn next_uncleared_index(&self, difficulty: Difficulty) -> usize {
        if difficulty == Difficulty::Endless {
            return self.endless_cleared as usize;
        }
        for idx in 0..PUZZLES_PER_DIFFICULTY {
            if !self.is_cleared(difficulty, idx as u16) {
                return idx;
            }
        }
        0
    }

    /// Updates cleared flags, clean streaks, best times, and returns [`VictoryInfo`].
    pub fn record_win(
        &mut self,
        difficulty: Difficulty,
        puzzle_index: u16,
        elapsed_secs: u32,
        check_count: u32,
    ) -> VictoryInfo {
        let was_unlocked = self.is_endless_unlocked();
        let prev_tier_cleared = self.cleared_count(difficulty);

        if difficulty == Difficulty::Endless {
            self.endless_cleared = self.endless_cleared.saturating_add(1);
        } else {
            self.set_cleared(difficulty, puzzle_index);
        }

        let slot = difficulty.slot_index();
        let clean_solve = check_count <= 1;
        if clean_solve {
            self.clean_streaks[slot] = self.clean_streaks[slot].saturating_add(1);
            if self.clean_streaks[slot] > self.best_clean_streaks[slot] {
                self.best_clean_streaks[slot] = self.clean_streaks[slot];
            }
        } else {
            self.clean_streaks[slot] = 0;
        }

        let best = &mut self.best_times_secs[slot];
        if *best == 0 || elapsed_secs < *best {
            *best = elapsed_secs;
        }

        let new_tier_cleared = self.cleared_count(difficulty);
        let milestone_unlocked = if difficulty != Difficulty::Endless
            && new_tier_cleared > prev_tier_cleared
            && new_tier_cleared.is_multiple_of(10)
        {
            Some(new_tier_cleared)
        } else {
            None
        };
        let difficulty_completed = difficulty != Difficulty::Endless
            && prev_tier_cleared < PUZZLES_PER_DIFFICULTY as u16
            && new_tier_cleared == PUZZLES_PER_DIFFICULTY as u16;
        let endless_just_unlocked = !was_unlocked && self.is_endless_unlocked();

        VictoryInfo {
            difficulty,
            puzzle_index,
            elapsed_secs,
            check_count,
            clean_solve,
            streak: self.clean_streaks[slot],
            milestone_unlocked,
            difficulty_completed,
            endless_just_unlocked,
        }
    }
}
