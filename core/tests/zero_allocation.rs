//! Zero-allocation guard for Sudoku Legacy hot-path board, rules, solver, and dataset operations.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use mp_runtime::prelude::*;
use sudoku_legacy_core::game::{
    CheckResult, Difficulty, EndlessCompletionProof, MAX_CELLS, PuzzleSession,
    compute_endless_state_hash, count_solutions, endless_seed, generate_complete_grid,
    generate_endless_board, is_valid_complete_grid, load_board, verify_endless_completion,
};

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

struct CountingAllocator;

// SAFETY: Every operation delegates directly to `System` with the caller's original
// layout/pointer, bumping `ALLOCATIONS` with relaxed ordering.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: Caller upholds `GlobalAlloc::alloc` size/alignment invariants.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` and `layout` come directly from a matching allocation.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: Caller upholds `GlobalAlloc::realloc` invariants for `ptr`/`layout`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn sudoku_hot_path_performs_zero_heap_allocations() {
    let before = ALLOCATIONS.load(Ordering::Relaxed);

    // Load Easy 6x6 and Hard 9x9 directly from embedded pack_v1.bin.
    let easy_board = load_board(Difficulty::Easy, 42).unwrap();
    let hard_board = load_board(Difficulty::Hard, 77).unwrap();

    // Exercise 6x6 session edits, notes, undo wraparound, manual check, and win.
    let mut easy = PuzzleSession::new(easy_board);
    let editable_easy = (0..easy.board.cell_count())
        .find(|&i| !easy.board.is_given(i))
        .unwrap();
    let wrong_easy = if easy.board.solution[editable_easy] == 6 {
        1
    } else {
        easy.board.solution[editable_easy] + 1
    };

    assert!(easy.toggle_note(editable_easy, 1));
    assert!(easy.toggle_note(editable_easy, 3));
    assert!(easy.set_digit(editable_easy, wrong_easy));
    assert!(matches!(
        easy.check(),
        CheckResult::Errors { wrong_count: 1 }
    ));
    easy.board.clear_error_flags();
    assert!(easy.erase_cell(editable_easy));
    assert!(easy.undo());

    // Push >256 edits into UndoRing to exercise wraparound without allocation.
    for step in 0..300u16 {
        let digit = ((step % 6) + 1) as u8;
        let _ = easy.set_digit(editable_easy, digit);
    }
    for _ in 0..256 {
        let _ = easy.undo();
    }

    for i in 0..easy.board.cell_count() {
        if !easy.board.is_given(i) {
            let sol = easy.board.solution[i];
            let _ = easy.set_digit(i, sol);
        }
    }
    assert_eq!(easy.check(), CheckResult::Won);

    // Exercise 9x9 solver, grid validation, and deterministic grid generation.
    let count = count_solutions(
        Difficulty::Hard,
        &hard_board.givens[..hard_board.cell_count()],
        2,
    );
    assert_eq!(count, 1);
    assert!(is_valid_complete_grid(
        Difficulty::Hard,
        &hard_board.solution[..hard_board.cell_count()]
    ));

    let mut rng = DeterministicRng::new(42);
    let mut generated = [0u8; MAX_CELLS];
    assert!(generate_complete_grid(
        Difficulty::Hard,
        &mut rng,
        &mut generated
    ));
    assert!(is_valid_complete_grid(Difficulty::Hard, &generated));

    let after = ALLOCATIONS.load(Ordering::Relaxed);
    assert_eq!(
        after,
        before,
        "Sudoku hot-path operations performed {} heap allocation(s)",
        after - before
    );

    let before_endless = ALLOCATIONS.load(Ordering::Relaxed);
    for idx in 0..5u32 {
        let board = generate_endless_board(idx);
        let seed = endless_seed(idx);
        let state_hash = compute_endless_state_hash(seed, &board.solution, 1, 95);
        let proof = EndlessCompletionProof {
            endless_index: idx as u16,
            seed,
            check_count: 1,
            elapsed_secs: 95,
            state_hash,
        };
        assert!(verify_endless_completion(&proof, &board.solution));
    }

    let after_endless = ALLOCATIONS.load(Ordering::Relaxed);
    assert_eq!(
        after_endless,
        before_endless,
        "Endless generation/verification allocated {} time(s)",
        after_endless - before_endless
    );
}
