//! Zero-allocation guard for 600+ MindPalace fixed ticks, touch input, and MSDF/SDF quad emission.

use std::alloc::{GlobalAlloc, Layout, System};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use mp_platform::FsAssetSource;
use mp_render_2d::QuadInstance;
use mp_runtime::GameApp;
use mp_runtime::prelude::*;
use mp_schema::validate_scene;
use sudoku_legacy_core::SudokuLegacy;
use sudoku_legacy_core::game::Difficulty;
use sudoku_legacy_core::ui::{
    CHECK_RECT, ERASE_RECT, NOTES_RECT, UNDO_RECT, cell_rect, numpad_rect,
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
fn runtime_gameplay_ticks_touches_and_quads_do_not_allocate() {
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

    let mut quads: Vec<QuadInstance> = Vec::with_capacity(4096);
    // Warm initialization, entity spawning, and quad buffer before counting.
    app.run_ticks(2);
    app.quads_into(&mut quads);

    let cell = cell_rect(Difficulty::Normal, 0, 2);
    let n1 = numpad_rect(Difficulty::Normal, 1).unwrap();
    let n5 = numpad_rect(Difficulty::Normal, 5).unwrap();

    let before = ALLOCATIONS.load(Ordering::Relaxed);
    for t in 0..600u64 {
        match t {
            10 => tap(&mut app, cell.cx, cell.cy, t),
            20 => tap(&mut app, NOTES_RECT.cx, NOTES_RECT.cy, t),
            30 => tap(&mut app, n1.cx, n1.cy, t),
            40 => tap(&mut app, NOTES_RECT.cx, NOTES_RECT.cy, t),
            50 => tap(&mut app, n5.cx, n5.cy, t),
            60 => tap(&mut app, CHECK_RECT.cx, CHECK_RECT.cy, t),
            160 => tap(&mut app, UNDO_RECT.cx, UNDO_RECT.cy, t),
            170 => tap(&mut app, ERASE_RECT.cx, ERASE_RECT.cy, t),
            _ => {}
        }
        app.step();
        app.quads_into(&mut quads);
    }
    let after = ALLOCATIONS.load(Ordering::Relaxed);
    assert_eq!(
        after,
        before,
        "Runtime gameplay tick or quad emission allocated {} time(s)",
        after - before
    );
    assert!(!quads.is_empty());
}
