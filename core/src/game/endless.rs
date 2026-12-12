//! Deterministic on-the-fly 9x9 Endless puzzle generator and completion `state_hash`.

use mp_runtime::prelude::*;

use super::board::{Board, Difficulty, MAX_CELLS};
use super::rules::{count_solutions, generate_complete_grid, is_valid_complete_grid};

/// Fixed domain seed XORed with the Endless index (`Xoshiro256++` via `DeterministicRng`).
pub const ENDLESS_BASE_SEED: u64 = 0x5355_444F_4B55_E001;

/// Minimum given clues for Hard+ Endless 9x9 puzzles.
pub const ENDLESS_MIN_CLUES: usize = 22;

/// Maximum given clues for Hard+ Endless 9x9 puzzles.
pub const ENDLESS_MAX_CLUES: usize = 25;

const MAX_GEN_ATTEMPTS: usize = 16;

/// Verified completion metadata for an Endless run (used for Play Games leaderboard integrity).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndlessCompletionProof {
    pub endless_index: u16,
    pub seed: u64,
    pub check_count: u32,
    pub elapsed_secs: u32,
    pub state_hash: u64,
}

/// Derives the deterministic seed for `endless_index` (`0`-based).
pub const fn endless_seed(endless_index: u32) -> u64 {
    ENDLESS_BASE_SEED ^ (endless_index as u64)
}

/// Deterministically generates a unique-solution Hard+ 9x9 Endless [`Board`] for `endless_index`.
///
/// Performs zero heap allocations.
pub fn generate_endless_board(endless_index: u32) -> Board {
    generate_endless_board_from_seed(endless_index as u16, endless_seed(endless_index))
}

/// Deterministically generates a unique-solution Hard+ 9x9 Endless [`Board`] from `seed`.
///
/// Performs zero heap allocations.
pub fn generate_endless_board_from_seed(puzzle_index: u16, seed: u64) -> Board {
    let mut rng = DeterministicRng::new(seed);
    let cell_count = Difficulty::Endless.cell_count();
    let mut solution = [0u8; MAX_CELLS];
    let mut order = [0usize; MAX_CELLS];

    let mut best_givens = [0u8; MAX_CELLS];
    let mut best_solution = [0u8; MAX_CELLS];
    let mut best_clues = usize::MAX;

    for _ in 0..MAX_GEN_ATTEMPTS {
        if !generate_complete_grid(Difficulty::Endless, &mut rng, &mut solution) {
            continue;
        }
        debug_assert!(is_valid_complete_grid(Difficulty::Endless, &solution));

        let mut givens = solution;
        for (i, slot) in order[..cell_count].iter_mut().enumerate() {
            *slot = i;
        }
        shuffle_indices(&mut rng, &mut order[..cell_count]);

        let span = (ENDLESS_MAX_CLUES - ENDLESS_MIN_CLUES + 1) as u32;
        let target_clues = ENDLESS_MIN_CLUES + rng.next_below(span) as usize;
        let mut clues = cell_count;

        for &idx in &order[..cell_count] {
            if clues <= target_clues {
                break;
            }
            let saved = givens[idx];
            givens[idx] = 0;
            if count_solutions(Difficulty::Endless, &givens[..cell_count], 2) == 1 {
                clues -= 1;
            } else {
                givens[idx] = saved;
            }
        }

        if clues < best_clues {
            best_clues = clues;
            best_givens = givens;
            best_solution = solution;
        }

        if (ENDLESS_MIN_CLUES..=ENDLESS_MAX_CLUES).contains(&clues) {
            return Board::new(Difficulty::Endless, puzzle_index, givens, solution);
        }
    }

    Board::new(
        Difficulty::Endless,
        puzzle_index,
        best_givens,
        best_solution,
    )
}

/// Computes the canonical 64-bit `state_hash` over a completed Endless run.
pub fn compute_endless_state_hash(
    seed: u64,
    final_grid: &[u8; MAX_CELLS],
    check_count: u32,
    elapsed_secs: u32,
) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    hash = fnv_mix(hash, b"SLEN1");
    hash = fnv_mix(hash, &seed.to_le_bytes());
    hash = fnv_mix(hash, &final_grid[..Difficulty::Endless.cell_count()]);
    hash = fnv_mix(hash, &check_count.to_le_bytes());
    hash = fnv_mix(hash, &elapsed_secs.to_le_bytes());
    hash
}

/// Re-derives the puzzle for `proof.endless_index` and verifies solution & canonical `state_hash`.
pub fn verify_endless_completion(
    proof: &EndlessCompletionProof,
    final_grid: &[u8; MAX_CELLS],
) -> bool {
    if proof.seed != endless_seed(u32::from(proof.endless_index)) {
        return false;
    }
    if !is_valid_complete_grid(Difficulty::Endless, final_grid) {
        return false;
    }
    let board = generate_endless_board_from_seed(proof.endless_index, proof.seed);
    let cell_count = Difficulty::Endless.cell_count();
    if final_grid[..cell_count] != board.solution[..cell_count] {
        return false;
    }
    let expected = compute_endless_state_hash(
        proof.seed,
        final_grid,
        proof.check_count,
        proof.elapsed_secs,
    );
    expected == proof.state_hash
}

fn shuffle_indices(rng: &mut DeterministicRng, indices: &mut [usize]) {
    for i in (1..indices.len()).rev() {
        let j = rng.next_below((i + 1) as u32) as usize;
        indices.swap(i, j);
    }
}

fn fnv_mix(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endless_generation_is_deterministic_for_identical_indices() {
        let a1 = generate_endless_board(0);
        let a2 = generate_endless_board(0);
        let b = generate_endless_board(1);

        assert_eq!(a1.difficulty, Difficulty::Endless);
        assert_eq!(a1.puzzle_index, 0);
        assert_eq!(a1.givens, a2.givens);
        assert_eq!(a1.solution, a2.solution);
        assert_ne!(a1.givens, b.givens);
        assert_ne!(a1.solution, b.solution);
    }

    #[test]
    fn endless_batch_of_20_has_unique_solutions_and_hard_plus_clues() {
        for idx in 0..20u32 {
            let board = generate_endless_board(idx);
            let count = board.cell_count();
            assert_eq!(board.difficulty, Difficulty::Endless);
            assert_eq!(board.puzzle_index, idx as u16);
            assert!(
                is_valid_complete_grid(Difficulty::Endless, &board.solution),
                "Endless #{idx} invalid solution"
            );
            assert_eq!(
                count_solutions(Difficulty::Endless, &board.givens[..count], 2),
                1,
                "Endless #{idx} does not have a unique solution"
            );
            let clues = board.givens[..count].iter().filter(|&&d| d != 0).count();
            assert!(
                (ENDLESS_MIN_CLUES..=ENDLESS_MAX_CLUES).contains(&clues),
                "Endless #{idx} clue count {clues} out of Hard+ range {ENDLESS_MIN_CLUES}..={ENDLESS_MAX_CLUES}"
            );
        }
    }

    #[test]
    fn endless_completion_state_hash_verifies_and_rejects_tampering() {
        let idx = 3u16;
        let seed = endless_seed(u32::from(idx));
        let board = generate_endless_board(u32::from(idx));
        let final_grid = board.solution;
        let check_count = 1u32;
        let elapsed_secs = 245u32;
        let state_hash = compute_endless_state_hash(seed, &final_grid, check_count, elapsed_secs);

        let proof = EndlessCompletionProof {
            endless_index: idx,
            seed,
            check_count,
            elapsed_secs,
            state_hash,
        };
        assert!(verify_endless_completion(&proof, &final_grid));

        // Tampering with hash, time, check count, seed, or grid cells must fail.
        let mut bad_hash = proof;
        bad_hash.state_hash ^= 1;
        assert!(!verify_endless_completion(&bad_hash, &final_grid));

        let mut bad_time = proof;
        bad_time.elapsed_secs += 1;
        assert!(!verify_endless_completion(&bad_time, &final_grid));

        let mut bad_checks = proof;
        bad_checks.check_count += 1;
        assert!(!verify_endless_completion(&bad_checks, &final_grid));

        let mut bad_seed = proof;
        bad_seed.seed ^= 2;
        assert!(!verify_endless_completion(&bad_seed, &final_grid));

        let mut swapped_grid = final_grid;
        swapped_grid.swap(0, 1);
        assert!(!verify_endless_completion(&proof, &swapped_grid));
    }
}
