//! Application navigation screens, progress stats, and `save_v1.bin` persistence.

pub mod save;
pub mod screen;
pub mod stats;

pub use save::{
    ActiveSlot, SAVE_ENCODED_LEN, SAVE_KEY, SAVE_MAGIC, SAVE_MAX_BYTES, SAVE_VERSION,
    SaveCodecError, SaveData, SettingsData,
};
pub use screen::{Screen, VictoryInfo};
pub use stats::{ProgressStats, TOTAL_FIXED_PUZZLES};
