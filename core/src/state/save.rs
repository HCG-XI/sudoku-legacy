//! Zero-allocation binary `save_v1.bin` serializer/deserializer and per-mode save slots.

use crate::game::{
    Difficulty, MAX_CELLS, PUZZLES_PER_DIFFICULTY, PuzzleSession, endless_seed,
    generate_endless_board_from_seed, load_board,
};
use crate::state::stats::ProgressStats;
use crate::ui::theme::ThemeId;

/// Storage key for persistent save data (Android encrypted store / host files).
pub const SAVE_KEY: &str = "save_v1.bin";

/// Binary magic header for `save_v1.bin`.
pub const SAVE_MAGIC: &[u8; 4] = b"SLSV";

/// Save format version.
pub const SAVE_VERSION: u8 = 1;

/// Fixed buffer ceiling for zero-allocation save serialization.
pub const SAVE_MAX_BYTES: usize = 1280;

/// Exact byte length of an encoded v1 save payload (`1148` bytes).
pub const SAVE_ENCODED_LEN: usize = 1148;

/// User-configurable preferences persisted across launches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsData {
    pub theme: ThemeId,
    pub audio_enabled: bool,
    pub haptics_enabled: bool,
    pub pure_classic: bool,
}

impl Default for SettingsData {
    fn default() -> Self {
        Self {
            theme: ThemeId::RetroNokia,
            audio_enabled: true,
            haptics_enabled: true,
            pure_classic: false,
        }
    }
}

/// Independent in-progress save slot for one difficulty mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActiveSlot {
    pub in_progress: bool,
    pub puzzle_index: u16,
    pub cells: [u8; MAX_CELLS],
    pub notes_mask: [u16; MAX_CELLS],
    pub elapsed_secs: u32,
    pub check_count: u32,
    pub endless_seed: u64,
}

impl Default for ActiveSlot {
    fn default() -> Self {
        Self {
            in_progress: false,
            puzzle_index: 0,
            cells: [0; MAX_CELLS],
            notes_mask: [0; MAX_CELLS],
            elapsed_secs: 0,
            check_count: 0,
            endless_seed: 0,
        }
    }
}

/// Complete persistent save state (`settings`, `progress`, `active_slots[4]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SaveData {
    pub settings: SettingsData,
    pub progress: ProgressStats,
    pub active_slots: [ActiveSlot; 4],
}

/// Errors returned when decoding `save_v1.bin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveCodecError {
    InvalidLength,
    InvalidHeader,
    UnsupportedVersion,
    ChecksumMismatch,
}

impl SaveData {
    /// Returns `true` if at least one difficulty slot is currently in progress.
    pub fn has_any_in_progress(&self) -> bool {
        self.active_slots.iter().any(|slot| slot.in_progress)
    }

    /// Returns `true` if `difficulty` has an in-progress slot.
    pub fn slot_in_progress(&self, difficulty: Difficulty) -> bool {
        self.active_slots[difficulty.slot_index()].in_progress
    }

    /// Snapshots `session` into its difficulty's active slot.
    pub fn store_session(&mut self, session: &PuzzleSession, elapsed_secs: u32, endless_seed: u64) {
        let board = &session.board;
        let slot = &mut self.active_slots[board.difficulty.slot_index()];
        slot.in_progress = !board.solved;
        slot.puzzle_index = board.puzzle_index;
        slot.cells = board.cells;
        slot.notes_mask = board.notes;
        slot.elapsed_secs = elapsed_secs;
        slot.check_count = board.check_count;
        slot.endless_seed = endless_seed;
    }

    /// Clears the active slot for `difficulty` (e.g. upon victory).
    pub fn clear_slot(&mut self, difficulty: Difficulty) {
        self.active_slots[difficulty.slot_index()] = ActiveSlot::default();
    }

    /// Restores a saved [`PuzzleSession`] and elapsed seconds for `difficulty` if in progress.
    pub fn restore_session(&self, difficulty: Difficulty) -> Option<(PuzzleSession, u32)> {
        let slot = &self.active_slots[difficulty.slot_index()];
        if !slot.in_progress {
            return None;
        }
        let mut board = if difficulty == Difficulty::Endless {
            let seed = if slot.endless_seed != 0 {
                slot.endless_seed
            } else {
                endless_seed(u32::from(slot.puzzle_index))
            };
            generate_endless_board_from_seed(slot.puzzle_index, seed)
        } else {
            if (slot.puzzle_index as usize) >= PUZZLES_PER_DIFFICULTY {
                return None;
            }
            load_board(difficulty, slot.puzzle_index as usize).ok()?
        };
        let count = board.cell_count();
        let max_d = board.max_digit();
        let valid_note_mask = (1u16 << max_d) - 1;
        for i in 0..count {
            if !board.is_given(i) {
                let val = slot.cells[i];
                if val <= max_d {
                    board.cells[i] = val;
                }
                if board.cells[i] == 0 {
                    board.notes[i] = slot.notes_mask[i] & valid_note_mask;
                } else {
                    board.notes[i] = 0;
                }
            }
        }
        board.check_count = slot.check_count;
        Some((PuzzleSession::new(board), slot.elapsed_secs))
    }

    /// Encodes `SaveData` into `out[..SAVE_ENCODED_LEN]` with zero heap allocations.
    pub fn encode_into(&self, out: &mut [u8; SAVE_MAX_BYTES]) -> usize {
        let mut cursor = 0usize;

        // 8-byte header
        out[cursor..cursor + 4].copy_from_slice(SAVE_MAGIC);
        cursor += 4;
        out[cursor] = SAVE_VERSION;
        cursor += 1;
        out[cursor..cursor + 3].copy_from_slice(&[0u8; 3]);
        cursor += 3;

        // 4-byte settings
        out[cursor] = self.settings.theme as u8;
        out[cursor + 1] = u8::from(self.settings.audio_enabled);
        out[cursor + 2] = u8::from(self.settings.haptics_enabled);
        out[cursor + 3] = u8::from(self.settings.pure_classic);
        cursor += 4;

        // 76-byte progress
        for word in self.progress.cleared_mask {
            write_u64(out, &mut cursor, word);
        }
        for streak in self.progress.clean_streaks {
            write_u16(out, &mut cursor, streak);
        }
        for best in self.progress.best_clean_streaks {
            write_u16(out, &mut cursor, best);
        }
        for best_time in self.progress.best_times_secs {
            write_u32(out, &mut cursor, best_time);
        }
        write_u32(out, &mut cursor, self.progress.endless_cleared);

        // 4 x 263-byte active slots = 1052 bytes
        for slot in &self.active_slots {
            out[cursor] = u8::from(slot.in_progress);
            out[cursor + 1] = 0;
            cursor += 2;
            write_u16(out, &mut cursor, slot.puzzle_index);
            out[cursor..cursor + MAX_CELLS].copy_from_slice(&slot.cells);
            cursor += MAX_CELLS;
            for mask in slot.notes_mask {
                write_u16(out, &mut cursor, mask);
            }
            write_u32(out, &mut cursor, slot.elapsed_secs);
            write_u32(out, &mut cursor, slot.check_count);
            write_u64(out, &mut cursor, slot.endless_seed);
        }

        // 8-byte FNV-1a checksum
        let checksum = fnv1a_64(&out[..cursor]);
        write_u64(out, &mut cursor, checksum);
        debug_assert_eq!(cursor, SAVE_ENCODED_LEN);
        cursor
    }

    /// Decodes and checksum-verifies `save_v1.bin` bytes with zero heap allocations.
    pub fn decode_from(bytes: &[u8]) -> Result<Self, SaveCodecError> {
        if bytes.len() != SAVE_ENCODED_LEN {
            return Err(SaveCodecError::InvalidLength);
        }
        if &bytes[0..4] != SAVE_MAGIC {
            return Err(SaveCodecError::InvalidHeader);
        }
        if bytes[4] != SAVE_VERSION {
            return Err(SaveCodecError::UnsupportedVersion);
        }

        let payload_len = SAVE_ENCODED_LEN - 8;
        let expected_sum =
            u64::from_le_bytes(bytes[payload_len..SAVE_ENCODED_LEN].try_into().unwrap());
        if fnv1a_64(&bytes[..payload_len]) != expected_sum {
            return Err(SaveCodecError::ChecksumMismatch);
        }

        let mut cursor = 8usize;
        let settings = SettingsData {
            theme: ThemeId::from_u8(bytes[cursor]),
            audio_enabled: bytes[cursor + 1] != 0,
            haptics_enabled: bytes[cursor + 2] != 0,
            pure_classic: bytes[cursor + 3] != 0,
        };
        cursor += 4;

        let mut progress = ProgressStats::default();
        for word in &mut progress.cleared_mask {
            *word = read_u64(bytes, &mut cursor);
        }
        for streak in &mut progress.clean_streaks {
            *streak = read_u16(bytes, &mut cursor);
        }
        for best in &mut progress.best_clean_streaks {
            *best = read_u16(bytes, &mut cursor);
        }
        for best_time in &mut progress.best_times_secs {
            *best_time = read_u32(bytes, &mut cursor);
        }
        progress.endless_cleared = read_u32(bytes, &mut cursor);

        let mut active_slots = [ActiveSlot::default(); 4];
        for slot in &mut active_slots {
            slot.in_progress = bytes[cursor] != 0;
            cursor += 2;
            slot.puzzle_index = read_u16(bytes, &mut cursor);
            slot.cells
                .copy_from_slice(&bytes[cursor..cursor + MAX_CELLS]);
            cursor += MAX_CELLS;
            for mask in &mut slot.notes_mask {
                *mask = read_u16(bytes, &mut cursor);
            }
            slot.elapsed_secs = read_u32(bytes, &mut cursor);
            slot.check_count = read_u32(bytes, &mut cursor);
            slot.endless_seed = read_u64(bytes, &mut cursor);
        }

        Ok(Self {
            settings,
            progress,
            active_slots,
        })
    }
}

fn write_u16(out: &mut [u8], cursor: &mut usize, val: u16) {
    out[*cursor..*cursor + 2].copy_from_slice(&val.to_le_bytes());
    *cursor += 2;
}

fn write_u32(out: &mut [u8], cursor: &mut usize, val: u32) {
    out[*cursor..*cursor + 4].copy_from_slice(&val.to_le_bytes());
    *cursor += 4;
}

fn write_u64(out: &mut [u8], cursor: &mut usize, val: u64) {
    out[*cursor..*cursor + 8].copy_from_slice(&val.to_le_bytes());
    *cursor += 8;
}

fn read_u16(bytes: &[u8], cursor: &mut usize) -> u16 {
    let val = u16::from_le_bytes(bytes[*cursor..*cursor + 2].try_into().unwrap());
    *cursor += 2;
    val
}

fn read_u32(bytes: &[u8], cursor: &mut usize) -> u32 {
    let val = u32::from_le_bytes(bytes[*cursor..*cursor + 4].try_into().unwrap());
    *cursor += 4;
    val
}

fn read_u64(bytes: &[u8], cursor: &mut usize) -> u64 {
    let val = u64::from_le_bytes(bytes[*cursor..*cursor + 8].try_into().unwrap());
    *cursor += 8;
    val
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}
