use std::collections::HashSet;

use super::{
    Board, CheckResult, DatasetError, Difficulty, MAX_CELLS, PACK_SIZE, PACK_V1_BYTES,
    PUZZLES_PER_DIFFICULTY, PuzzleSession, UNDO_CAPACITY, UndoEntry, UndoRing, count_solutions,
    is_valid_complete_grid, load_board, load_builtin_puzzle, load_puzzle_from_bytes, solve_into,
};

fn first_editable_cell(board: &Board) -> usize {
    (0..board.cell_count())
        .find(|&i| !board.is_given(i))
        .expect("puzzle has at least one editable cell")
}

fn first_given_cell(board: &Board) -> usize {
    (0..board.cell_count())
        .find(|&i| board.is_given(i))
        .expect("puzzle has at least one given cell")
}

#[test]
fn grid_dimensions_and_box_mapping_6x6_and_9x9() {
    let easy = load_board(Difficulty::Easy, 0).unwrap();
    assert_eq!(easy.grid_size(), 6);
    assert_eq!(easy.box_dims(), (2, 3));
    assert_eq!(easy.cell_count(), 36);
    assert_eq!(easy.max_digit(), 6);
    assert_eq!(easy.box_index(0, 0), 0);
    assert_eq!(easy.box_index(1, 2), 0);
    assert_eq!(easy.box_index(0, 3), 1);
    assert_eq!(easy.box_index(2, 0), 2);
    assert_eq!(easy.box_index(5, 5), 5);
    assert_eq!(easy.cell_index(5, 5), Some(35));
    assert_eq!(easy.cell_index(6, 0), None);
    assert_eq!(easy.row_col(35), Some((5, 5)));
    assert_eq!(easy.row_col(36), None);

    let hard = load_board(Difficulty::Hard, 0).unwrap();
    assert_eq!(hard.grid_size(), 9);
    assert_eq!(hard.box_dims(), (3, 3));
    assert_eq!(hard.cell_count(), 81);
    assert_eq!(hard.max_digit(), 9);
    assert_eq!(hard.box_index(0, 0), 0);
    assert_eq!(hard.box_index(4, 4), 4);
    assert_eq!(hard.box_index(8, 8), 8);
}

#[test]
fn given_cells_are_immutable() {
    let board = load_board(Difficulty::Normal, 0).unwrap();
    let given_idx = first_given_cell(&board);
    let original = board.cell_value(given_idx);
    let mut session = PuzzleSession::new(board);

    assert!(!session.set_digit(given_idx, 1));
    assert!(!session.set_digit(given_idx, 9));
    assert!(!session.erase_cell(given_idx));
    assert!(!session.toggle_note(given_idx, 2));
    assert_eq!(session.board.cell_value(given_idx), original);
    assert_eq!(session.board.note_mask(given_idx), 0);
    assert!(session.undo.is_empty());
}

#[test]
fn notes_bitmask_erase_and_undo_restore() {
    let board = load_board(Difficulty::Easy, 0).unwrap();
    let idx = first_editable_cell(&board);
    let mut session = PuzzleSession::new(board);

    assert!(session.toggle_note(idx, 2));
    assert!(session.toggle_note(idx, 5));
    assert!(session.board.has_note(idx, 2));
    assert!(session.board.has_note(idx, 5));
    assert!(!session.board.has_note(idx, 3));

    // Toggle note off.
    assert!(session.toggle_note(idx, 2));
    assert!(!session.board.has_note(idx, 2));
    assert!(session.board.has_note(idx, 5));

    // Placing a digit clears notes, and Undo restores them.
    assert!(session.set_digit(idx, 4));
    assert_eq!(session.board.cell_value(idx), 4);
    assert_eq!(session.board.note_mask(idx), 0);
    assert!(!session.toggle_note(idx, 1)); // cannot toggle notes while digit is placed

    assert!(session.undo());
    assert_eq!(session.board.cell_value(idx), 0);
    assert!(session.board.has_note(idx, 5));

    // Erase clears notes, and Undo restores them.
    assert!(session.erase_cell(idx));
    assert_eq!(session.board.note_mask(idx), 0);
    assert!(session.undo());
    assert!(session.board.has_note(idx, 5));
}

#[test]
fn undo_ring_overwrites_oldest_past_capacity() {
    let mut ring = UndoRing::new();
    assert_eq!(ring.capacity(), UNDO_CAPACITY);
    assert!(ring.is_empty());

    let total_pushes = UNDO_CAPACITY + 44;
    for step in 0..total_pushes {
        ring.push(UndoEntry {
            cell_idx: (step % 81) as u8,
            prev_value: (step % 10) as u8,
            prev_notes: step as u16,
        });
    }

    assert_eq!(ring.len(), UNDO_CAPACITY);

    for expected in (44..total_pushes).rev() {
        let popped = ring.pop().expect("entry present");
        assert_eq!(popped.prev_notes, expected as u16);
    }
    assert!(ring.is_empty());
    assert_eq!(ring.pop(), None);
}

#[test]
fn manual_check_behavior_and_win_detection() {
    let board = load_board(Difficulty::Normal, 3).unwrap();
    let idx_a = first_editable_cell(&board);
    let wrong_digit = if board.solution[idx_a] == 9 {
        1
    } else {
        board.solution[idx_a] + 1
    };
    let mut session = PuzzleSession::new(board);

    // No auto-error checking on input.
    assert!(session.set_digit(idx_a, wrong_digit));
    assert!(!session.board.is_error_flagged(idx_a));
    assert_eq!(session.board.check_count, 0);

    // Manual Check flags wrong user cell without altering its value or revealing answer.
    assert_eq!(session.check(), CheckResult::Errors { wrong_count: 1 });
    assert_eq!(session.board.check_count, 1);
    assert!(session.board.is_error_flagged(idx_a));
    assert_eq!(session.board.cell_value(idx_a), wrong_digit);

    // Fixing cell to solution clears flag; incomplete board returns ValidIncomplete.
    let right_digit = session.board.solution[idx_a];
    assert!(session.set_digit(idx_a, right_digit));
    assert!(!session.board.is_error_flagged(idx_a));
    assert_eq!(session.check(), CheckResult::ValidIncomplete);
    assert_eq!(session.board.check_count, 2);
    assert!(!session.board.solved);

    // Filling remaining cells and checking triggers Won and locks board.
    for i in 0..session.board.cell_count() {
        if !session.board.is_given(i) {
            let sol = session.board.solution[i];
            let _ = session.set_digit(i, sol);
        }
    }
    assert_eq!(session.check(), CheckResult::Won);
    assert_eq!(session.board.check_count, 3);
    assert!(session.board.solved);
    assert!(!session.set_digit(idx_a, wrong_digit));
    assert!(!session.erase_cell(idx_a));
    assert!(!session.undo());
}

#[test]
fn dataset_error_cases() {
    assert_eq!(
        load_puzzle_from_bytes(b"BAD!", Difficulty::Easy, 0),
        Err(DatasetError::InvalidHeader)
    );
    assert_eq!(
        load_puzzle_from_bytes(b"SLPK\x01\x00\x00\x00", Difficulty::Easy, 0),
        Err(DatasetError::InvalidLength)
    );
    assert_eq!(
        load_builtin_puzzle(Difficulty::Endless, 0),
        Err(DatasetError::UnsupportedDifficulty)
    );
    assert_eq!(
        load_builtin_puzzle(Difficulty::Hard, PUZZLES_PER_DIFFICULTY),
        Err(DatasetError::IndexOutOfBounds)
    );
    assert_eq!(PACK_V1_BYTES.len(), PACK_SIZE);
}

#[test]
fn all_300_puzzles_have_unique_solutions_and_valid_tiers() {
    let specs = [
        (Difficulty::Easy, 14usize..=18),
        (Difficulty::Normal, 32usize..=36),
        (Difficulty::Hard, 23usize..=27),
    ];

    let mut total_checked = 0usize;
    for (difficulty, clue_range) in specs {
        let cell_count = difficulty.cell_count();
        let mut seen_givens = HashSet::with_capacity(PUZZLES_PER_DIFFICULTY);

        for index in 0..PUZZLES_PER_DIFFICULTY {
            let puzzle = load_builtin_puzzle(difficulty, index).unwrap();
            assert!(
                is_valid_complete_grid(difficulty, &puzzle.solution[..cell_count]),
                "{difficulty:?} #{index} invalid solution"
            );

            let clues = puzzle.givens[..cell_count]
                .iter()
                .filter(|&&d| d != 0)
                .count();
            assert!(
                clue_range.contains(&clues),
                "{difficulty:?} #{index} clue count {clues} out of {clue_range:?}"
            );

            for i in 0..cell_count {
                let g = puzzle.givens[i];
                if g != 0 {
                    assert_eq!(g, puzzle.solution[i]);
                }
            }

            let solutions = count_solutions(difficulty, &puzzle.givens[..cell_count], 2);
            assert_eq!(
                solutions, 1,
                "{difficulty:?} #{index} does not have a unique solution (count={solutions})"
            );

            let mut solved = [0u8; MAX_CELLS];
            assert!(solve_into(
                difficulty,
                &puzzle.givens[..cell_count],
                &mut solved
            ));
            assert_eq!(&solved[..cell_count], &puzzle.solution[..cell_count]);

            // Confirm no duplicate puzzles within the tier.
            let key: [u8; MAX_CELLS] = puzzle.givens;
            assert!(
                seen_givens.insert(key),
                "{difficulty:?} #{index} is a duplicate puzzle"
            );
            total_checked += 1;
        }
    }
    assert_eq!(total_checked, 300);
}
