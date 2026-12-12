use std::path::Path;
use std::sync::Arc;

use mp_platform::FsAssetSource;
use mp_runtime::GameApp;
use mp_runtime::prelude::*;
use mp_schema::{TextMsdf, validate_scene};

use crate::SudokuLegacy;
use crate::game::{Difficulty, PUZZLES_PER_DIFFICULTY};
use crate::state::{SAVE_ENCODED_LEN, SAVE_MAX_BYTES, SaveCodecError, SaveData, Screen};
use crate::ui::theme::{MODERN_FONT_REF, PIXEL_FONT_REF, ThemeId};

use super::{
    BACK_RECT, CHECK_RECT, ERASE_RECT, ERROR_FLASH_TICKS, GameplayState, MENU_BACK_RECT,
    NOTES_RECT, PAUSE_RECT, SETTINGS_BACK_RECT, TOAST_TICKS, ToastKind, UNDO_RECT, UiAction,
    VICTORY_NEXT_RECT, apply_loaded_save, cell_rect, diff_btn_rect, hit_test, hit_test_screen,
    main_menu_btn_rect, numpad_rect, on_back_press, on_focus_lost, settings_btn_rect,
    take_pending_save, theme_chip_rect,
};

fn build_test_app() -> GameApp {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scene_path = manifest_dir
        .parent()
        .unwrap()
        .join("scenes/main.scene.json");
    let scene_text = std::fs::read_to_string(&scene_path).unwrap();
    let scene = validate_scene(&scene_path.display().to_string(), &scene_text).unwrap();
    let source = Arc::new(FsAssetSource::new(
        scene_path.parent().unwrap().parent().unwrap(),
    ));
    let mut app =
        GameApp::from_scene_with_source_and_plugin(scene, 42, source, scene_path, &SudokuLegacy)
            .unwrap();
    app.run_ticks(1);
    app
}

fn tap(app: &mut GameApp, x: f32, y: f32, tick: u64) {
    app.push_touch_event(TouchEvent {
        pointer_id: 0,
        x,
        y,
        phase: TouchPhase::Down,
        timestamp_us: tick * 16_667,
    });
    app.step();
}

#[test]
fn hit_test_covers_grid_toolbar_action_bar_and_dynamic_numpad() {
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
    state.screen = Screen::Gameplay;
    let idx = (0..state.session.board.cell_count())
        .find(|&i| !state.session.board.is_given(i))
        .unwrap();

    state.apply_action(UiAction::SelectCell(idx));
    state.apply_action(UiAction::ToggleNotes);
    assert!(state.notes_mode);
    state.apply_action(UiAction::PressDigit(1));
    state.apply_action(UiAction::PressDigit(4));
    assert!(state.session.board.has_note(idx, 1));
    assert!(state.session.board.has_note(idx, 4));
    state.apply_action(UiAction::ToggleNotes);
    assert!(!state.notes_mode);

    let sol = state.session.board.solution[idx];
    let wrong = if sol == 6 { 1 } else { sol + 1 };
    state.apply_action(UiAction::PressDigit(wrong));
    state.apply_action(UiAction::Check);
    assert!(state.session.board.is_error_flagged(idx));
    assert_eq!(state.error_flash_ticks, ERROR_FLASH_TICKS);
    assert_eq!(state.toast_kind, ToastKind::Errors(1));

    for _ in 0..ERROR_FLASH_TICKS {
        state.tick();
    }
    assert!(!state.session.board.is_error_flagged(idx));

    for _ in 0..(TOAST_TICKS - ERROR_FLASH_TICKS) {
        state.tick();
    }
    assert_eq!(state.toast_kind, ToastKind::None);

    state.apply_action(UiAction::PressDigit(sol));
    state.apply_action(UiAction::Check);
    assert_eq!(state.toast_kind, ToastKind::ValidIncomplete);

    state.apply_action(UiAction::Undo);
    assert_eq!(state.session.board.cell_value(idx), wrong);
    state.apply_action(UiAction::Erase);
    assert_eq!(state.session.board.cell_value(idx), 0);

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

#[test]
fn numpad_7_to_9_labels_restore_after_9x9_to_6x6_to_9x9() {
    let mut app = build_test_app();
    let play_btn = main_menu_btn_rect(1);
    let easy_btn = diff_btn_rect(0);
    let normal_btn = diff_btn_rect(1);
    let hard_btn = diff_btn_rect(2);

    // Normal 9x9 -> numpad 7..=9 visible & labeled.
    tap(&mut app, play_btn.cx, play_btn.cy, 1);
    tap(&mut app, normal_btn.cx, normal_btn.cy, 2);

    // Back -> Play New -> Easy 6x6 -> numpad 7..=9 hidden.
    tap(&mut app, BACK_RECT.cx, BACK_RECT.cy, 3);
    tap(&mut app, play_btn.cx, play_btn.cy, 4);
    tap(&mut app, easy_btn.cx, easy_btn.cy, 5);

    // Back -> Play New -> Hard 9x9 -> numpad 7..=9 MUST be visible AND labeled "7", "8", "9".
    tap(&mut app, BACK_RECT.cx, BACK_RECT.cy, 6);
    tap(&mut app, play_btn.cx, play_btn.cy, 7);
    tap(&mut app, hard_btn.cx, hard_btn.cy, 8);

    let dir = app
        .find_named("director")
        .and_then(|id| app.entity(id))
        .unwrap();
    let entities = {
        let world = app.world().world();
        let state = world.get::<&GameplayState>(dir).unwrap();
        assert_eq!(state.screen, Screen::Gameplay);
        assert_eq!(state.session.board.difficulty, Difficulty::Hard);
        state.entities.unwrap()
    };

    for (offset, expected) in ["7", "8", "9"].iter().enumerate() {
        let text_id = entities.grid.numpad_texts[6 + offset];
        let entity = app.entity(text_id).unwrap();
        let text = app.world().world().get::<&TextMsdf>(entity).unwrap();
        assert_eq!(text.text, *expected);
        assert!(
            text.color[3] > 0.9,
            "numpad {expected} label must be visible"
        );
    }
}

#[test]
fn screen_flow_continue_endless_lock_settings_howto_and_victory() {
    let mut state = GameplayState::new(Difficulty::Normal, 0);
    assert_eq!(state.screen, Screen::MainMenu);
    assert!(!state.save.has_any_in_progress());

    // Continue is disabled on first launch.
    assert_eq!(
        hit_test_screen(
            state.screen,
            &state.save,
            Difficulty::Normal,
            false,
            main_menu_btn_rect(0).cx,
            main_menu_btn_rect(0).cy,
        ),
        None
    );

    // HowToPlay open & back.
    state.apply_action(UiAction::MenuHowTo);
    assert_eq!(state.screen, Screen::HowToPlay);
    assert_eq!(
        hit_test_screen(
            state.screen,
            &state.save,
            Difficulty::Normal,
            false,
            MENU_BACK_RECT.cx,
            MENU_BACK_RECT.cy,
        ),
        Some(UiAction::NavigateBack)
    );
    state.apply_action(UiAction::NavigateBack);
    assert_eq!(state.screen, Screen::MainMenu);

    // Settings toggles + theme switch.
    state.apply_action(UiAction::MenuSettings);
    assert_eq!(state.screen, Screen::Settings);
    state.apply_action(UiAction::ToggleAudio);
    state.apply_action(UiAction::ToggleHaptics);
    state.apply_action(UiAction::TogglePureClassic);
    state.apply_action(UiAction::SetTheme(ThemeId::DarkMinimal));
    assert!(!state.save.settings.audio_enabled);
    assert!(!state.save.settings.haptics_enabled);
    assert!(state.save.settings.pure_classic);
    assert_eq!(state.save.settings.theme, ThemeId::DarkMinimal);
    assert_eq!(
        hit_test_screen(
            state.screen,
            &state.save,
            Difficulty::Normal,
            false,
            SETTINGS_BACK_RECT.cx,
            SETTINGS_BACK_RECT.cy,
        ),
        Some(UiAction::NavigateBack)
    );
    state.apply_action(UiAction::NavigateBack);
    assert_eq!(state.screen, Screen::MainMenu);

    // Endless locked at 299/300, unlocked at 300/300.
    state.apply_action(UiAction::MenuPlayNew);
    assert_eq!(
        state.screen,
        Screen::DifficultySelect {
            continue_only: false
        }
    );
    assert_eq!(
        hit_test_screen(
            state.screen,
            &state.save,
            Difficulty::Normal,
            false,
            diff_btn_rect(3).cx,
            diff_btn_rect(3).cy,
        ),
        None
    );
    for d in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] {
        for idx in 0..PUZZLES_PER_DIFFICULTY as u16 {
            state.save.progress.set_cleared(d, idx);
        }
    }
    assert!(state.save.progress.is_endless_unlocked());
    assert_eq!(
        hit_test_screen(
            state.screen,
            &state.save,
            Difficulty::Normal,
            false,
            diff_btn_rect(3).cx,
            diff_btn_rect(3).cy,
        ),
        Some(UiAction::SelectDifficulty(Difficulty::Endless))
    );

    // Reset progress for Normal #0, start game, place a digit, return to menu -> Continue enabled only for Normal.
    state.save = SaveData::default();
    state.apply_action(UiAction::SelectDifficulty(Difficulty::Normal));
    assert_eq!(state.screen, Screen::Gameplay);
    let editable = (0..state.session.board.cell_count())
        .find(|&i| !state.session.board.is_given(i))
        .unwrap();
    let sol = state.session.board.solution[editable];
    state.apply_action(UiAction::SelectCell(editable));
    state.apply_action(UiAction::PressDigit(sol));
    state.apply_action(UiAction::Back);
    assert_eq!(state.screen, Screen::MainMenu);
    assert!(state.save.has_any_in_progress());

    state.apply_action(UiAction::MenuContinue);
    assert_eq!(
        state.screen,
        Screen::DifficultySelect {
            continue_only: true
        }
    );
    assert_eq!(
        hit_test_screen(
            state.screen,
            &state.save,
            Difficulty::Normal,
            false,
            diff_btn_rect(0).cx,
            diff_btn_rect(0).cy,
        ),
        None
    );
    assert_eq!(
        hit_test_screen(
            state.screen,
            &state.save,
            Difficulty::Normal,
            false,
            diff_btn_rect(1).cx,
            diff_btn_rect(1).cy,
        ),
        Some(UiAction::SelectDifficulty(Difficulty::Normal))
    );

    // Resume Normal, complete puzzle, Check triggers Victory, Next Puzzle advances to #1.
    state.apply_action(UiAction::SelectDifficulty(Difficulty::Normal));
    assert_eq!(state.session.board.cell_value(editable), sol);
    for i in 0..state.session.board.cell_count() {
        if !state.session.board.is_given(i) {
            let s = state.session.board.solution[i];
            let _ = state.session.set_digit(i, s);
        }
    }
    state.apply_action(UiAction::Check);
    assert_eq!(state.screen, Screen::Victory);
    assert!(state.save.progress.is_cleared(Difficulty::Normal, 0));
    assert!(!state.save.slot_in_progress(Difficulty::Normal));
    assert_eq!(
        hit_test_screen(
            state.screen,
            &state.save,
            Difficulty::Normal,
            false,
            VICTORY_NEXT_RECT.cx,
            VICTORY_NEXT_RECT.cy,
        ),
        Some(UiAction::VictoryNext)
    );
    state.apply_action(UiAction::VictoryNext);
    assert_eq!(state.screen, Screen::Gameplay);
    assert_eq!(state.session.board.puzzle_index, 1);
}

#[test]
fn save_v1_round_trip_corruption_and_restart_persistence() {
    let mut app = build_test_app();
    // Navigate to Settings -> set Classic Paper + Pure Classic -> start Easy 6x6 -> edit cell.
    tap(
        &mut app,
        main_menu_btn_rect(3).cx,
        main_menu_btn_rect(3).cy,
        1,
    );
    tap(&mut app, theme_chip_rect(2).cx, theme_chip_rect(2).cy, 2);
    tap(
        &mut app,
        settings_btn_rect(2).cx,
        settings_btn_rect(2).cy,
        3,
    );
    tap(&mut app, SETTINGS_BACK_RECT.cx, SETTINGS_BACK_RECT.cy, 4);
    tap(
        &mut app,
        main_menu_btn_rect(1).cx,
        main_menu_btn_rect(1).cy,
        5,
    );
    tap(&mut app, diff_btn_rect(0).cx, diff_btn_rect(0).cy, 6);

    let cell = cell_rect(Difficulty::Easy, 0, 0);
    tap(&mut app, cell.cx, cell.cy, 7);
    let n2 = numpad_rect(Difficulty::Easy, 2).unwrap();
    tap(&mut app, n2.cx, n2.cy, 8);

    // Verify Classic Paper uses the modern sans font and Retro Nokia uses pixel font.
    {
        let dir = app
            .find_named("director")
            .and_then(|id| app.entity(id))
            .unwrap();
        let state = app.world().world().get::<&GameplayState>(dir).unwrap();
        let title_id = state.entities.unwrap().grid.header_title;
        drop(state);
        let title_entity = app.entity(title_id).unwrap();
        let text = app.world().world().get::<&TextMsdf>(title_entity).unwrap();
        assert_eq!(text.font, MODERN_FONT_REF);
        assert_ne!(text.font, PIXEL_FONT_REF);
    }

    // Trigger focus lost -> pauses, hides grid, encodes save_v1.bin.
    on_focus_lost(&mut app);
    let mut buf = [0u8; SAVE_MAX_BYTES];
    let len = take_pending_save(&mut app, &mut buf).expect("auto-save pending after focus lost");
    assert_eq!(len, SAVE_ENCODED_LEN);

    // Corrupt checksum fails cleanly.
    let mut corrupted = buf;
    corrupted[10] ^= 0xFF;
    assert_eq!(
        SaveData::decode_from(&corrupted[..len]),
        Err(SaveCodecError::ChecksumMismatch)
    );

    // Simulate fresh app restart and reload save_v1.bin.
    let mut app2 = build_test_app();
    assert!(apply_loaded_save(&mut app2, &buf[..len]));
    tap(
        &mut app2,
        main_menu_btn_rect(0).cx,
        main_menu_btn_rect(0).cy,
        1,
    );
    tap(&mut app2, diff_btn_rect(0).cx, diff_btn_rect(0).cy, 2);

    let dir2 = app2
        .find_named("director")
        .and_then(|id| app2.entity(id))
        .unwrap();
    let state2 = app2.world().world().get::<&GameplayState>(dir2).unwrap();
    assert_eq!(state2.save.settings.theme, ThemeId::ClassicPaper);
    assert!(state2.save.settings.pure_classic);
    assert_eq!(state2.screen, Screen::Gameplay);
    assert_eq!(state2.session.board.difficulty, Difficulty::Easy);

    // Back press navigates from Gameplay -> MainMenu (true), and at MainMenu returns false.
    drop(state2);
    assert!(on_back_press(&mut app2));
    assert!(!on_back_press(&mut app2));
}
