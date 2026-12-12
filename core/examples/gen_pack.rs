//! Deterministic offline generator for `assets/puzzles/pack_v1.bin`.
//!
//! Generates 100 Easy (6x6), 100 Normal (9x9), and 100 Hard (9x9) unique-solution
//! puzzles using MindPalace `DeterministicRng` (`Xoshiro256++`).

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use mp_runtime::prelude::*;
use sudoku_legacy_core::game::{
    Difficulty, MAX_CELLS, count_solutions, generate_complete_grid, is_valid_complete_grid,
};

const PACK_MAGIC: &[u8; 4] = b"SLPK";
const PACK_VERSION: u8 = 1;
const PUZZLES_PER_TIER: usize = 100;
const MASTER_SEED: u64 = 0x5355_444F_4B55_0001;

struct TierSpec {
    label: &'static str,
    difficulty: Difficulty,
    min_clues: usize,
    max_clues: usize,
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn shuffle_indices(rng: &mut DeterministicRng, indices: &mut [usize]) {
    for i in (1..indices.len()).rev() {
        let j = rng.next_below((i + 1) as u32) as usize;
        indices.swap(i, j);
    }
}

fn generate_tier(spec: &TierSpec, rng: &mut DeterministicRng, out: &mut Vec<u8>) {
    let cell_count = spec.difficulty.cell_count();
    let mut seen: HashSet<u64> = HashSet::with_capacity(PUZZLES_PER_TIER * 2);
    let mut min_seen = usize::MAX;
    let mut max_seen = 0usize;
    let mut generated = 0usize;

    let mut solution = [0u8; MAX_CELLS];
    let mut order = [0usize; MAX_CELLS];

    while generated < PUZZLES_PER_TIER {
        if !generate_complete_grid(spec.difficulty, rng, &mut solution) {
            continue;
        }
        debug_assert!(is_valid_complete_grid(spec.difficulty, &solution));

        let mut givens = solution;
        for (i, slot) in order[..cell_count].iter_mut().enumerate() {
            *slot = i;
        }
        shuffle_indices(rng, &mut order[..cell_count]);

        let span = (spec.max_clues - spec.min_clues + 1) as u32;
        let target_clues = spec.min_clues + rng.next_below(span) as usize;
        let mut clues = cell_count;

        for &idx in &order[..cell_count] {
            if clues <= target_clues {
                break;
            }
            let saved = givens[idx];
            givens[idx] = 0;
            if count_solutions(spec.difficulty, &givens[..cell_count], 2) == 1 {
                clues -= 1;
            } else {
                givens[idx] = saved;
            }
        }

        if clues < spec.min_clues || clues > spec.max_clues {
            continue;
        }
        // Final verification before accepting.
        if count_solutions(spec.difficulty, &givens[..cell_count], 2) != 1 {
            continue;
        }

        let hash = fnv1a_64(&givens[..cell_count]);
        if !seen.insert(hash) {
            continue;
        }

        out.extend_from_slice(&givens[..cell_count]);
        out.extend_from_slice(&solution[..cell_count]);
        min_seen = min_seen.min(clues);
        max_seen = max_seen.max(clues);
        generated += 1;
    }

    println!(
        "Tier {:6}: {} puzzles, clues {}..={}",
        spec.label, generated, min_seen, max_seen
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let start = Instant::now();
    let mut rng = DeterministicRng::new(MASTER_SEED);

    let mut payload = Vec::with_capacity(39_608);
    payload.extend_from_slice(PACK_MAGIC);
    payload.push(PACK_VERSION);
    payload.extend_from_slice(&[0u8; 3]);

    let tiers = [
        TierSpec {
            label: "Easy",
            difficulty: Difficulty::Easy,
            min_clues: 14,
            max_clues: 18,
        },
        TierSpec {
            label: "Normal",
            difficulty: Difficulty::Normal,
            min_clues: 32,
            max_clues: 36,
        },
        TierSpec {
            label: "Hard",
            difficulty: Difficulty::Hard,
            min_clues: 23,
            max_clues: 27,
        },
    ];

    for spec in &tiers {
        generate_tier(spec, &mut rng, &mut payload);
    }

    let core_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out_path = core_dir
        .parent()
        .expect("workspace root")
        .join("assets/puzzles/pack_v1.bin");
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = File::create(&out_path)?;
    file.write_all(&payload)?;
    file.sync_all()?;

    println!(
        "Wrote {} ({} bytes) in {:.2?}",
        out_path.display(),
        payload.len(),
        start.elapsed()
    );
    Ok(())
}
