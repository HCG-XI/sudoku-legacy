//! Zero-allocation guard for 600+ MindPalace fixed ticks across menus, themes, gameplay, and auto-save.

use std::alloc::{GlobalAlloc, Layout, System};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use mp_platform::FsAssetSource;
use mp_render_2d::QuadInstance;
use mp_runtime::GameApp;
use mp_runtime::prelude::*;
use mp_schema::validate_scene;
use sudoku_legacy_core::game::Difficulty;
use sudoku_legacy_core::services::SERVICE_QUEUE_CAP;
use sudoku_legacy_core::ui::{
    BACK_RECT, CHECK_RECT, ERASE_RECT, NOTES_RECT, PAUSE_RECT, PAUSE_RESUME_RECT,
    PURE_CLASSIC_INFO_RECT, PURE_CLASSIC_POPUP_RECT, SETTINGS_BACK_RECT, UNDO_RECT, cell_rect,
    diff_btn_rect, main_menu_btn_rect, numpad_rect, settings_btn_rect, theme_chip_rect,
};
use sudoku_legacy_core::{
    HapticCue, SAVE_MAX_BYTES, ServiceCommand, SudokuLegacy, on_focus_lost, take_pending_haptics,
    take_pending_save, take_pending_services,
};

static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

struct CountingAllocator;

// SAFETY: Delegates directly to `System` while tracking allocation count.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: Caller upholds `GlobalAlloc::alloc` invariants.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` and `layout` come directly from a matching allocation.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: Caller upholds `GlobalAlloc::realloc` invariants.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn tap(app: &mut GameApp, x: f32, y: f32, tick: u64) {
    app.push_touch_event(TouchEvent {
        pointer_id: 0,
        x,
        y,
        phase: TouchPhase::Down,
        timestamp_us: tick * 16_667,
    });
    app.push_touch_event(TouchEvent {
        pointer_id: 0,
        x,
        y,
        phase: TouchPhase::Up,
        timestamp_us: tick * 16_667 + 1_000,
    });
}

#[test]
fn runtime_menu_themes_gameplay_and_autosave_do_not_allocate() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scene_path = manifest_dir
        .parent()
        .unwrap()
        .join("scenes/main.scene.json");
    let scene_text = std::fs::read_to_string(&scene_path).unwrap();
    let scene = validate_scene(&scene_path.display().to_string(), &scene_text).unwrap();

    let plugin = SudokuLegacy;
    let source = Arc::new(FsAssetSource::new(
        scene_path.parent().unwrap().parent().unwrap(),
    ));
    let mut app =
        GameApp::from_scene_with_source_and_plugin(scene, 42, source, scene_path, &plugin).unwrap();
    app.set_audio(AudioHandle::null(plugin.audio_bank().unwrap()));

    let mut quads: Vec<QuadInstance> = Vec::with_capacity(4096);
    let mut save_buf = [0u8; SAVE_MAX_BYTES];
    let mut haptic_buf = [HapticCue::InputTap; 8];
    let mut service_buf = [ServiceCommand::RequestConsent; SERVICE_QUEUE_CAP];
    // Warm initialization, entity spawning, audio queue flush, and quad buffer before counting.
    app.run_ticks(2);
    app.quads_into(&mut quads);
    let _ = take_pending_haptics(&mut app, &mut haptic_buf);
    let _ = take_pending_services(&mut app, &mut service_buf);

    let cell = cell_rect(Difficulty::Normal, 0, 2);
    let n1 = numpad_rect(Difficulty::Normal, 1).unwrap();
    let n5 = numpad_rect(Difficulty::Normal, 5).unwrap();

    let before = ALLOCATIONS.load(Ordering::Relaxed);
    for t in 0..600u64 {
        match t {
            5 => tap(
                &mut app,
                main_menu_btn_rect(3).cx,
                main_menu_btn_rect(3).cy,
                t,
            ), // Settings
            8 => tap(
                &mut app,
                settings_btn_rect(0).cx,
                settings_btn_rect(0).cy,
                t,
            ), // Audio OFF
            9 => tap(
                &mut app,
                settings_btn_rect(0).cx,
                settings_btn_rect(0).cy,
                t,
            ), // Audio ON
            10 => tap(&mut app, theme_chip_rect(1).cx, theme_chip_rect(1).cy, t), // Dark Minimal
            12 => tap(
                &mut app,
                PURE_CLASSIC_INFO_RECT.cx,
                PURE_CLASSIC_INFO_RECT.cy,
                t,
            ), // ? open
            14 => tap(
                &mut app,
                PURE_CLASSIC_POPUP_RECT.cx,
                PURE_CLASSIC_POPUP_RECT.cy,
                t,
            ), // ? dismiss
            15 => tap(&mut app, theme_chip_rect(2).cx, theme_chip_rect(2).cy, t), // Classic Paper
            20 => tap(
                &mut app,
                settings_btn_rect(2).cx,
                settings_btn_rect(2).cy,
                t,
            ), // Pure Classic
            25 => tap(&mut app, theme_chip_rect(0).cx, theme_chip_rect(0).cy, t), // Retro Nokia
            27 => tap(
                &mut app,
                settings_btn_rect(3).cx,
                settings_btn_rect(3).cy,
                t,
            ), // Leaderboard
            28 => tap(
                &mut app,
                settings_btn_rect(4).cx,
                settings_btn_rect(4).cy,
                t,
            ), // Achievements
            29 => tap(
                &mut app,
                settings_btn_rect(5).cx,
                settings_btn_rect(5).cy,
                t,
            ), // Watch an Ad
            30 => tap(&mut app, SETTINGS_BACK_RECT.cx, SETTINGS_BACK_RECT.cy, t), // Main Menu
            35 => tap(
                &mut app,
                main_menu_btn_rect(1).cx,
                main_menu_btn_rect(1).cy,
                t,
            ), // Play New
            40 => tap(&mut app, diff_btn_rect(1).cx, diff_btn_rect(1).cy, t),     // Normal 9x9
            50 => tap(&mut app, cell.cx, cell.cy, t),
            60 => tap(&mut app, NOTES_RECT.cx, NOTES_RECT.cy, t),
            70 => tap(&mut app, n1.cx, n1.cy, t),
            80 => tap(&mut app, NOTES_RECT.cx, NOTES_RECT.cy, t),
            90 => tap(&mut app, n5.cx, n5.cy, t),
            100 => tap(&mut app, CHECK_RECT.cx, CHECK_RECT.cy, t),
            200 => tap(&mut app, UNDO_RECT.cx, UNDO_RECT.cy, t),
            210 => tap(&mut app, ERASE_RECT.cx, ERASE_RECT.cy, t),
            220 => tap(&mut app, PAUSE_RECT.cx, PAUSE_RECT.cy, t),
            230 => tap(&mut app, PAUSE_RESUME_RECT.cx, PAUSE_RESUME_RECT.cy, t),
            240 => tap(&mut app, PAUSE_RECT.cx, PAUSE_RECT.cy, t),
            250 => tap(&mut app, BACK_RECT.cx, BACK_RECT.cy, t),
            260 => {
                on_focus_lost(&mut app);
                let _ = take_pending_save(&mut app, &mut save_buf);
            }
            _ => {}
        }
        app.step();
        let _ = take_pending_haptics(&mut app, &mut haptic_buf);
        let _ = take_pending_services(&mut app, &mut service_buf);
        app.quads_into(&mut quads);
    }
    let after = ALLOCATIONS.load(Ordering::Relaxed);
    assert_eq!(
        after,
        before,
        "Runtime menu/theme/gameplay/audio/autosave loop allocated {} time(s)",
        after - before
    );
    assert!(!quads.is_empty());

    // Now unlock Endless and enter Endless #1 through the runtime UI, then verify 600 Endless ticks allocate 0 bytes.
    let dir = app
        .find_named("director")
        .and_then(|id| app.entity(id))
        .unwrap();
    {
        let mut state = app
            .world_mut()
            .world_mut()
            .get::<&mut sudoku_legacy_core::ui::GameplayState>(dir)
            .unwrap();
        for d in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] {
            for idx in 0..sudoku_legacy_core::game::PUZZLES_PER_DIFFICULTY as u16 {
                state.save.progress.set_cleared(d, idx);
            }
        }
        state.visual_dirty = true;
    }

    let before_endless = ALLOCATIONS.load(Ordering::Relaxed);
    for t in 0..600u64 {
        match t {
            5 => tap(
                &mut app,
                main_menu_btn_rect(1).cx,
                main_menu_btn_rect(1).cy,
                600 + t,
            ), // Play New
            10 => tap(&mut app, diff_btn_rect(3).cx, diff_btn_rect(3).cy, 600 + t), // Endless #1
            20 => tap(&mut app, cell.cx, cell.cy, 600 + t),
            30 => tap(&mut app, NOTES_RECT.cx, NOTES_RECT.cy, 600 + t),
            40 => tap(&mut app, n1.cx, n1.cy, 600 + t),
            50 => tap(&mut app, NOTES_RECT.cx, NOTES_RECT.cy, 600 + t),
            60 => tap(&mut app, n5.cx, n5.cy, 600 + t),
            70 => tap(&mut app, CHECK_RECT.cx, CHECK_RECT.cy, 600 + t),
            120 => tap(&mut app, UNDO_RECT.cx, UNDO_RECT.cy, 600 + t),
            130 => tap(&mut app, PAUSE_RECT.cx, PAUSE_RECT.cy, 600 + t),
            140 => tap(
                &mut app,
                PAUSE_RESUME_RECT.cx,
                PAUSE_RESUME_RECT.cy,
                600 + t,
            ),
            150 => {
                on_focus_lost(&mut app);
                let _ = take_pending_save(&mut app, &mut save_buf);
            }
            _ => {}
        }
        app.step();
        let _ = take_pending_haptics(&mut app, &mut haptic_buf);
        let _ = take_pending_services(&mut app, &mut service_buf);
        app.quads_into(&mut quads);
    }
    let after_endless = ALLOCATIONS.load(Ordering::Relaxed);
    assert_eq!(
        after_endless,
        before_endless,
        "Endless runtime gameplay loop allocated {} time(s)",
        after_endless - before_endless
    );
}
