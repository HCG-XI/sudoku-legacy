use crate::game::Difficulty;

use super::{
    BACK_RECT, CHECK_RECT, ERASE_RECT, ERROR_FLASH_TICKS, GameplayState, NOTES_RECT, PAUSE_RECT,
    TOAST_TICKS, ToastKind, UNDO_RECT, UiAction, cell_rect, hit_test, numpad_rect,
};

#[test]
fn hit_test_covers_grid_toolbar_action_bar_and_dynamic_numpad() {
    // Easy 6x6: cell (0,0), cell (5,5), numpad 1..=6 valid, 7..=9 absent.
    let c0 = cell_rect(Difficulty::Easy, 0, 0);
    assert_eq!(
        hit_test(Difficulty::Easy, false, c0.cx, c0.cy),
        Some(UiAction::SelectCell(0))
    );
    let c35 = cell_rect(Difficulty::Easy, 5, 5);
    assert_eq!(
        hit_test(Difficulty::Easy, false, c35.cx, c35.cy),
        Some(UiAction::SelectCell(35))
    );
    for d in 1..=6u8 {
        let r = numpad_rect(Difficulty::Easy, d).unwrap();
        assert_eq!(
            hit_test(Difficulty::Easy, false, r.cx, r.cy),
            Some(UiAction::PressDigit(d))
        );
    }
    assert!(numpad_rect(Difficulty::Easy, 7).is_none());

    // Normal 9x9: cell (8,8), numpad 1..=9 valid.
    let c80 = cell_rect(Difficulty::Normal, 8, 8);
    assert_eq!(
        hit_test(Difficulty::Normal, false, c80.cx, c80.cy),
        Some(UiAction::SelectCell(80))
    );
    for d in 1..=9u8 {
        let r = numpad_rect(Difficulty::Normal, d).unwrap();
        assert_eq!(
            hit_test(Difficulty::Normal, false, r.cx, r.cy),
            Some(UiAction::PressDigit(d))
        );
    }

    // Action Bar & mini toolbar & Pause.
    assert_eq!(
        hit_test(Difficulty::Normal, false, CHECK_RECT.cx, CHECK_RECT.cy),
        Some(UiAction::Check)
    );
    assert_eq!(
        hit_test(Difficulty::Normal, false, BACK_RECT.cx, BACK_RECT.cy),
        Some(UiAction::Back)
    );
    assert_eq!(
        hit_test(Difficulty::Normal, false, UNDO_RECT.cx, UNDO_RECT.cy),
        Some(UiAction::Undo)
    );
    assert_eq!(
        hit_test(Difficulty::Normal, false, ERASE_RECT.cx, ERASE_RECT.cy),
        Some(UiAction::Erase)
    );
    assert_eq!(
        hit_test(Difficulty::Normal, false, NOTES_RECT.cx, NOTES_RECT.cy),
        Some(UiAction::ToggleNotes)
    );
    assert_eq!(
        hit_test(Difficulty::Normal, false, PAUSE_RECT.cx, PAUSE_RECT.cy),
        Some(UiAction::Pause)
    );

    // While paused, only Pause is hittable.
    assert_eq!(
        hit_test(Difficulty::Normal, true, CHECK_RECT.cx, CHECK_RECT.cy),
        None
    );
    assert_eq!(
        hit_test(Difficulty::Normal, true, PAUSE_RECT.cx, PAUSE_RECT.cy),
        Some(UiAction::Pause)
    );
}

#[test]
fn gameplay_flow_notes_check_flash_toast_undo_erase_and_pause() {
    let mut state = GameplayState::new(Difficulty::Easy, 0);
    let idx = (0..state.session.board.cell_count())
        .find(|&i| !state.session.board.is_given(i))
        .unwrap();

    // Select cell, toggle Notes, add notes 1 and 4, toggle off Notes.
    state.apply_action(UiAction::SelectCell(idx));
    state.apply_action(UiAction::ToggleNotes);
    assert!(state.notes_mode);
    state.apply_action(UiAction::PressDigit(1));
    state.apply_action(UiAction::PressDigit(4));
    assert!(state.session.board.has_note(idx, 1));
    assert!(state.session.board.has_note(idx, 4));
    state.apply_action(UiAction::ToggleNotes);
    assert!(!state.notes_mode);

    // Place a wrong digit -> Check flashes error + toast.
    let sol = state.session.board.solution[idx];
    let wrong = if sol == 6 { 1 } else { sol + 1 };
    state.apply_action(UiAction::PressDigit(wrong));
    state.apply_action(UiAction::Check);
    assert!(state.session.board.is_error_flagged(idx));
    assert_eq!(state.error_flash_ticks, ERROR_FLASH_TICKS);
    assert_eq!(state.toast_kind, ToastKind::Errors(1));

    // Advance ERROR_FLASH_TICKS -> error highlight clears automatically.
    for _ in 0..ERROR_FLASH_TICKS {
        state.tick();
    }
    assert!(!state.session.board.is_error_flagged(idx));

    // Advance remaining toast ticks -> toast clears.
    for _ in 0..(TOAST_TICKS - ERROR_FLASH_TICKS) {
        state.tick();
    }
    assert_eq!(state.toast_kind, ToastKind::None);

    // Place correct digit -> Check triggers ValidIncomplete toast.
    state.apply_action(UiAction::PressDigit(sol));
    state.apply_action(UiAction::Check);
    assert_eq!(state.toast_kind, ToastKind::ValidIncomplete);

    // Undo and Erase work cleanly.
    state.apply_action(UiAction::Undo);
    assert_eq!(state.session.board.cell_value(idx), wrong);
    state.apply_action(UiAction::Erase);
    assert_eq!(state.session.board.cell_value(idx), 0);

    // Pause stops timer & ignores non-Pause actions until resumed.
    let ticks_before = state.elapsed_ticks;
    state.apply_action(UiAction::Pause);
    assert!(state.paused);
    state.apply_action(UiAction::PressDigit(sol));
    assert_eq!(state.session.board.cell_value(idx), 0);
    state.tick();
    assert_eq!(state.elapsed_ticks, ticks_before);
    state.apply_action(UiAction::Pause);
    assert!(!state.paused);
}
