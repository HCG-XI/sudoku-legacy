//! 2D Sudoku grid rendering, layout geometry, and zero-allocation ECS entity pool.

use std::fmt::Write as _;

use mp_runtime::prelude::*;
use mp_schema::{ShapeKind, ShapeSdf, TextAlign, TextMsdf, Transform};

use crate::game::{Board, Difficulty, MAX_CELLS};

/// Canvas reference size in logical pixels (`1080x2400` portrait).
pub const CANVAS_WIDTH: f32 = 1080.0;
pub const CANVAS_HEIGHT: f32 = 2400.0;

/// Scene-relative baked MSDF font reference (must match `scenes/*.scene.json`).
pub const FONT_REF: &str = "../assets/fonts/silkscreen.msdf.json";

/// Grid geometry constants (`972 = 9 * 108 = 6 * 162` for zero sub-pixel seams).
pub const GRID_SIDE: f32 = 972.0;
pub const GRID_LEFT: f32 = 54.0;
pub const GRID_TOP: f32 = 280.0;
pub const GRID_CENTER_X: f32 = 540.0;
pub const GRID_CENTER_Y: f32 = GRID_TOP + GRID_SIDE * 0.5;
pub const OUTER_BORDER_WIDTH: f32 = 8.0;
pub const SUBBOX_DIVIDER_WIDTH: f32 = 8.0;

/// Axis-aligned rectangle defined by center `(cx, cy)` and size `(w, h)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub cx: f32,
    pub cy: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(cx: f32, cy: f32, w: f32, h: f32) -> Self {
        Self { cx, cy, w, h }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        let hw = self.w * 0.5;
        let hh = self.h * 0.5;
        x >= self.cx - hw && x <= self.cx + hw && y >= self.cy - hh && y <= self.cy + hh
    }
}

pub const PAUSE_RECT: Rect = Rect::new(970.0, 192.0, 112.0, 84.0);
pub const TOAST_RECT: Rect = Rect::new(540.0, 1312.0, 972.0, 68.0);

pub const CHECK_RECT: Rect = Rect::new(204.0, 1432.0, 300.0, 108.0);
pub const TIMER_RECT: Rect = Rect::new(540.0, 1432.0, 292.0, 108.0);
pub const BACK_RECT: Rect = Rect::new(876.0, 1432.0, 300.0, 108.0);

pub const UNDO_RECT: Rect = Rect::new(204.0, 1582.0, 300.0, 96.0);
pub const ERASE_RECT: Rect = Rect::new(540.0, 1582.0, 300.0, 96.0);
pub const NOTES_RECT: Rect = Rect::new(876.0, 1582.0, 300.0, 96.0);

pub const NUMPAD_ROW1_Y: f32 = 1764.0;
pub const NUMPAD_ROW2_Y: f32 = 1936.0;
pub const NUMPAD_KEY_H: f32 = 144.0;

/// Returns the bounding [`Rect`] of numpad key `digit` (`1..=max_digit`) for `difficulty`.
pub fn numpad_rect(difficulty: Difficulty, digit: u8) -> Option<Rect> {
    if digit == 0 || digit > difficulty.max_digit() {
        return None;
    }
    let idx = (digit - 1) as usize;
    match difficulty {
        Difficulty::Easy => {
            // 2 rows of 3 wide keys (digits 1..=3, 4..=6).
            let key_w = 300.0;
            let gap = 36.0;
            let step = key_w + gap;
            let (row_y, col) = if idx < 3 {
                (NUMPAD_ROW1_Y, idx)
            } else {
                (NUMPAD_ROW2_Y, idx - 3)
            };
            let cx = 540.0 + (col as f32 - 1.0) * step;
            Some(Rect::new(cx, row_y, key_w, NUMPAD_KEY_H))
        }
        Difficulty::Normal | Difficulty::Hard | Difficulty::Endless => {
            // Row 1: 1..=5, Row 2: 6..=9.
            let key_w = 178.0;
            let gap = 20.0;
            let step = key_w + gap;
            if idx < 5 {
                let cx = 540.0 + (idx as f32 - 2.0) * step;
                Some(Rect::new(cx, NUMPAD_ROW1_Y, key_w, NUMPAD_KEY_H))
            } else {
                let col = idx - 5;
                let cx = 540.0 + (col as f32 - 1.5) * step;
                Some(Rect::new(cx, NUMPAD_ROW2_Y, key_w, NUMPAD_KEY_H))
            }
        }
    }
}

/// Returns the bounding [`Rect`] for cell `(row, col)` of `difficulty`.
pub fn cell_rect(difficulty: Difficulty, row: usize, col: usize) -> Rect {
    let size = difficulty.grid_size() as f32;
    let cell_side = GRID_SIDE / size;
    let cx = GRID_LEFT + (col as f32 + 0.5) * cell_side;
    let cy = GRID_TOP + (row as f32 + 0.5) * cell_side;
    Rect::new(cx, cy, cell_side, cell_side)
}

/// Retro Nokia palette for Phase 2 (Phase 3 extends into theme presets).
struct NokiaPalette;

impl NokiaPalette {
    const FRAME_FILL: [f32; 4] = [0.06, 0.14, 0.08, 1.0];
    const FRAME_BORDER: [f32; 4] = [0.88, 0.98, 0.85, 1.0];
    const DIVIDER: [f32; 4] = [0.88, 0.98, 0.85, 1.0];

    const GIVEN_FILL: [f32; 4] = [0.075, 0.18, 0.105, 1.0];
    const USER_FILL: [f32; 4] = [0.145, 0.295, 0.185, 1.0];
    const PEER_FILL: [f32; 4] = [0.195, 0.365, 0.24, 1.0];
    const CELL_BORDER: [f32; 4] = [0.35, 0.55, 0.39, 1.0];

    const SELECTED_FILL: [f32; 4] = [0.82, 0.96, 0.74, 1.0];
    const SELECTED_BORDER: [f32; 4] = [0.04, 0.10, 0.05, 1.0];

    const ERROR_FILL: [f32; 4] = [0.68, 0.16, 0.14, 1.0];
    const ERROR_BORDER: [f32; 4] = [1.0, 0.56, 0.38, 1.0];

    const GIVEN_TEXT: [f32; 4] = [0.95, 1.0, 0.92, 1.0];
    const USER_TEXT: [f32; 4] = [0.76, 0.99, 0.48, 1.0];
    const SELECTED_TEXT: [f32; 4] = [0.04, 0.10, 0.05, 1.0];
    const ERROR_TEXT: [f32; 4] = [1.0, 0.96, 0.92, 1.0];
    const NOTE_TEXT: [f32; 4] = [0.74, 0.91, 0.72, 1.0];
    const SELECTED_NOTE_TEXT: [f32; 4] = [0.08, 0.18, 0.10, 1.0];

    const BTN_FILL: [f32; 4] = [0.15, 0.31, 0.19, 1.0];
    const BTN_BORDER: [f32; 4] = [0.78, 0.94, 0.76, 1.0];
    const BTN_TEXT: [f32; 4] = [0.92, 0.99, 0.89, 1.0];

    const BTN_ACTIVE_FILL: [f32; 4] = [0.82, 0.96, 0.74, 1.0];
    const BTN_ACTIVE_BORDER: [f32; 4] = [0.06, 0.15, 0.08, 1.0];
    const BTN_ACTIVE_TEXT: [f32; 4] = [0.05, 0.12, 0.06, 1.0];

    const TIMER_FILL: [f32; 4] = [0.08, 0.19, 0.11, 1.0];
    const TIMER_BORDER: [f32; 4] = [0.42, 0.64, 0.46, 1.0];

    const TOAST_INFO_FILL: [f32; 4] = [0.18, 0.42, 0.25, 1.0];
    const TOAST_INFO_BORDER: [f32; 4] = [0.80, 0.97, 0.75, 1.0];
    const TOAST_ERR_FILL: [f32; 4] = [0.58, 0.15, 0.13, 1.0];
    const TOAST_ERR_BORDER: [f32; 4] = [1.0, 0.56, 0.38, 1.0];

    const PAUSE_FILL: [f32; 4] = [0.08, 0.18, 0.10, 0.96];
}

/// Toast notification state rendered below the Sudoku grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    None,
    ValidIncomplete,
    Errors(u8),
    Won,
    Paused,
    ModeSwitched(Difficulty),
}

/// Preallocated ECS entity IDs for the Sudoku gameplay HUD and 81-cell grid.
///
/// `ShapeSdf` entities always emit `z_layer = 0.0` in MindPalace, so draw order among
/// shapes follows ascending `StableId`: frame -> cells -> sub-box dividers -> overlays/buttons.
#[derive(Clone, Copy, Debug)]
pub struct GridViewEntities {
    pub header_title: StableId,
    pub difficulty_label: StableId,
    pub grid_frame: StableId,
    pub cells: [StableId; MAX_CELLS],
    pub dividers: [StableId; 4],
    pub pause_overlay: StableId,
    pub pause_overlay_text: StableId,

    pub pause_btn: StableId,
    pub pause_text: StableId,

    pub toast_bg: StableId,
    pub toast_text: StableId,

    pub check_btn: StableId,
    pub check_text: StableId,
    pub timer_box: StableId,
    pub timer_text: StableId,
    pub back_btn: StableId,
    pub back_text: StableId,

    pub undo_btn: StableId,
    pub undo_text: StableId,
    pub erase_btn: StableId,
    pub erase_text: StableId,
    pub notes_btn: StableId,
    pub notes_text: StableId,

    pub numpad_btns: [StableId; 9],
    pub numpad_texts: [StableId; 9],

    pub cell_digits: [StableId; MAX_CELLS],
    pub cell_notes: [StableId; MAX_CELLS],
}

/// Baseline compensation so single-line Silkscreen MSDF text centers vertically at `cy`.
#[inline]
const fn baseline_y_single(cy: f32, size_px: f32) -> f32 {
    cy + 0.3125 * size_px
}

/// Baseline compensation for `line_count`-line Silkscreen MSDF text centered at `cy`.
#[inline]
fn baseline_y_multiline(cy: f32, size_px: f32, line_count: usize) -> f32 {
    let lines = line_count.max(1) as f32;
    cy + (0.3125 - (lines - 1.0) * 0.5 * 1.28) * size_px
}

fn spawn_rect(
    app: &mut GameApp,
    rect: Rect,
    corner_radius: f32,
    fill: [f32; 4],
    border: [f32; 4],
    border_width: f32,
) -> StableId {
    let (id, entity) = app.spawn();
    let _ = app.world_mut().world_mut().insert(
        entity,
        (
            Transform {
                x: rect.cx,
                y: rect.cy,
                rot: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
            },
            ShapeSdf {
                shape: ShapeKind::RoundedRect,
                size: [rect.w, rect.h],
                corner_radius,
                fill,
                border,
                border_width,
                shadow_feather: 0.0,
                shadow_offset: [0.0, 0.0],
                shadow_strength: 0.0,
            },
        ),
    );
    id
}

struct TextSpec<'a> {
    x: f32,
    y: f32,
    size: f32,
    color: [f32; 4],
    align: TextAlign,
    initial: &'a str,
    reserve: usize,
}

fn spawn_text(app: &mut GameApp, spec: TextSpec<'_>) -> StableId {
    let (id, entity) = app.spawn();
    let mut text = String::with_capacity(spec.reserve.max(spec.initial.len()));
    text.push_str(spec.initial);
    let _ = app.world_mut().world_mut().insert(
        entity,
        (
            Transform {
                x: spec.x,
                y: spec.y,
                rot: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
            },
            TextMsdf {
                font: FONT_REF.to_owned(),
                text,
                size: spec.size,
                color: spec.color,
                z_layer: 10.0,
                max_width: None,
                align: spec.align,
            },
        ),
    );
    id
}

/// View parameters passed to [`GridViewEntities::sync`].
#[derive(Clone, Copy, Debug)]
pub struct GridViewState<'a> {
    pub board: &'a Board,
    pub selected_cell: Option<usize>,
    pub notes_mode: bool,
    pub paused: bool,
    pub elapsed_secs: u64,
    pub toast_kind: ToastKind,
}

impl GridViewEntities {
    /// Spawns all fixed-capacity HUD and grid entities once during initialization.
    pub fn spawn_all(app: &mut GameApp) -> Self {
        let header_title = app.find_named("header_title").unwrap_or_else(|| {
            spawn_text(
                app,
                TextSpec {
                    x: 54.0,
                    y: baseline_y_single(192.0, 34.0),
                    size: 34.0,
                    color: NokiaPalette::BTN_TEXT,
                    align: TextAlign::Left,
                    initial: "SUDOKU # 1/100",
                    reserve: 48,
                },
            )
        });
        if let Some(entity) = app.entity(header_title) {
            if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                t.x = 54.0;
                t.y = baseline_y_single(192.0, 34.0);
            }
            if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                let extra = 48usize.saturating_sub(text.text.capacity());
                if extra > 0 {
                    text.text.reserve(extra);
                }
            }
        }

        let difficulty_label = spawn_text(
            app,
            TextSpec {
                x: 888.0,
                y: baseline_y_single(192.0, 26.0),
                size: 26.0,
                color: NokiaPalette::USER_TEXT,
                align: TextAlign::Right,
                initial: "NORMAL 9X9",
                reserve: 24,
            },
        );

        // 1. Outer frame (lowest shape StableId).
        let grid_frame = spawn_rect(
            app,
            Rect::new(
                GRID_CENTER_X,
                GRID_CENTER_Y,
                GRID_SIDE + OUTER_BORDER_WIDTH * 2.0,
                GRID_SIDE + OUTER_BORDER_WIDTH * 2.0,
            ),
            12.0,
            NokiaPalette::FRAME_FILL,
            NokiaPalette::FRAME_BORDER,
            OUTER_BORDER_WIDTH,
        );

        // 2. 81 cell tiles.
        let mut cells = [StableId(0); MAX_CELLS];
        for slot in &mut cells {
            *slot = spawn_rect(
                app,
                Rect::new(GRID_CENTER_X, GRID_CENTER_Y, 108.0, 108.0),
                4.0,
                NokiaPalette::USER_FILL,
                NokiaPalette::CELL_BORDER,
                1.5,
            );
        }

        // 3. 4 sub-box dividers (drawn cleanly on top of all cell tiles).
        let mut dividers = [StableId(0); 4];
        for slot in &mut dividers {
            *slot = spawn_rect(
                app,
                Rect::new(
                    GRID_CENTER_X,
                    GRID_CENTER_Y,
                    SUBBOX_DIVIDER_WIDTH,
                    GRID_SIDE,
                ),
                0.0,
                NokiaPalette::DIVIDER,
                NokiaPalette::DIVIDER,
                0.0,
            );
        }

        // 4. Pause grid cover (hidden unless paused).
        let pause_overlay = spawn_rect(
            app,
            Rect::new(GRID_CENTER_X, GRID_CENTER_Y, GRID_SIDE, GRID_SIDE),
            10.0,
            NokiaPalette::PAUSE_FILL,
            NokiaPalette::FRAME_BORDER,
            6.0,
        );
        let pause_overlay_text = spawn_text(
            app,
            TextSpec {
                x: GRID_CENTER_X,
                y: baseline_y_multiline(GRID_CENTER_Y, 34.0, 2),
                size: 34.0,
                color: NokiaPalette::BTN_TEXT,
                align: TextAlign::Center,
                initial: "PAUSED\nTAP || TO RESUME",
                reserve: 36,
            },
        );

        // 5. Buttons and toast background.
        let pause_btn = spawn_rect(
            app,
            PAUSE_RECT,
            12.0,
            NokiaPalette::BTN_FILL,
            NokiaPalette::BTN_BORDER,
            4.0,
        );
        let pause_text = spawn_text(
            app,
            TextSpec {
                x: PAUSE_RECT.cx,
                y: baseline_y_single(PAUSE_RECT.cy, 30.0),
                size: 30.0,
                color: NokiaPalette::BTN_TEXT,
                align: TextAlign::Center,
                initial: "||",
                reserve: 8,
            },
        );

        let toast_bg = spawn_rect(
            app,
            TOAST_RECT,
            12.0,
            NokiaPalette::TOAST_INFO_FILL,
            NokiaPalette::TOAST_INFO_BORDER,
            3.0,
        );
        let toast_text = spawn_text(
            app,
            TextSpec {
                x: TOAST_RECT.cx,
                y: baseline_y_single(TOAST_RECT.cy, 26.0),
                size: 26.0,
                color: NokiaPalette::BTN_TEXT,
                align: TextAlign::Center,
                initial: "",
                reserve: 64,
            },
        );

        let check_btn = spawn_rect(
            app,
            CHECK_RECT,
            14.0,
            NokiaPalette::BTN_FILL,
            NokiaPalette::BTN_BORDER,
            4.0,
        );
        let check_text = spawn_text(
            app,
            TextSpec {
                x: CHECK_RECT.cx,
                y: baseline_y_single(CHECK_RECT.cy, 30.0),
                size: 30.0,
                color: NokiaPalette::BTN_TEXT,
                align: TextAlign::Center,
                initial: "CHECK",
                reserve: 16,
            },
        );

        let timer_box = spawn_rect(
            app,
            TIMER_RECT,
            14.0,
            NokiaPalette::TIMER_FILL,
            NokiaPalette::TIMER_BORDER,
            3.0,
        );
        let timer_text = spawn_text(
            app,
            TextSpec {
                x: TIMER_RECT.cx,
                y: baseline_y_single(TIMER_RECT.cy, 32.0),
                size: 32.0,
                color: NokiaPalette::GIVEN_TEXT,
                align: TextAlign::Center,
                initial: "00:00",
                reserve: 16,
            },
        );

        let back_btn = spawn_rect(
            app,
            BACK_RECT,
            14.0,
            NokiaPalette::BTN_FILL,
            NokiaPalette::BTN_BORDER,
            4.0,
        );
        let back_text = spawn_text(
            app,
            TextSpec {
                x: BACK_RECT.cx,
                y: baseline_y_single(BACK_RECT.cy, 30.0),
                size: 30.0,
                color: NokiaPalette::BTN_TEXT,
                align: TextAlign::Center,
                initial: "BACK",
                reserve: 16,
            },
        );

        let undo_btn = spawn_rect(
            app,
            UNDO_RECT,
            14.0,
            NokiaPalette::BTN_FILL,
            NokiaPalette::BTN_BORDER,
            4.0,
        );
        let undo_text = spawn_text(
            app,
            TextSpec {
                x: UNDO_RECT.cx,
                y: baseline_y_single(UNDO_RECT.cy, 28.0),
                size: 28.0,
                color: NokiaPalette::BTN_TEXT,
                align: TextAlign::Center,
                initial: "UNDO",
                reserve: 16,
            },
        );

        let erase_btn = spawn_rect(
            app,
            ERASE_RECT,
            14.0,
            NokiaPalette::BTN_FILL,
            NokiaPalette::BTN_BORDER,
            4.0,
        );
        let erase_text = spawn_text(
            app,
            TextSpec {
                x: ERASE_RECT.cx,
                y: baseline_y_single(ERASE_RECT.cy, 28.0),
                size: 28.0,
                color: NokiaPalette::BTN_TEXT,
                align: TextAlign::Center,
                initial: "ERASE",
                reserve: 16,
            },
        );

        let notes_btn = spawn_rect(
            app,
            NOTES_RECT,
            14.0,
            NokiaPalette::BTN_FILL,
            NokiaPalette::BTN_BORDER,
            4.0,
        );
        let notes_text = spawn_text(
            app,
            TextSpec {
                x: NOTES_RECT.cx,
                y: baseline_y_single(NOTES_RECT.cy, 28.0),
                size: 28.0,
                color: NokiaPalette::BTN_TEXT,
                align: TextAlign::Center,
                initial: "NOTES",
                reserve: 16,
            },
        );

        // 6. Dynamic numpad (9 reusable key shapes + digit labels).
        let mut numpad_btns = [StableId(0); 9];
        let mut numpad_texts = [StableId(0); 9];
        for i in 0..9 {
            let rect = numpad_rect(Difficulty::Normal, (i + 1) as u8).unwrap();
            numpad_btns[i] = spawn_rect(
                app,
                rect,
                16.0,
                NokiaPalette::BTN_FILL,
                NokiaPalette::BTN_BORDER,
                4.0,
            );
            let mut label = String::with_capacity(4);
            let _ = write!(label, "{}", i + 1);
            numpad_texts[i] = spawn_text(
                app,
                TextSpec {
                    x: rect.cx,
                    y: baseline_y_single(rect.cy, 46.0),
                    size: 46.0,
                    color: NokiaPalette::BTN_TEXT,
                    align: TextAlign::Center,
                    initial: &label,
                    reserve: 4,
                },
            );
        }

        // 7. 81 cell main digits and 81 mini-grid note texts.
        let mut cell_digits = [StableId(0); MAX_CELLS];
        let mut cell_notes = [StableId(0); MAX_CELLS];
        for i in 0..MAX_CELLS {
            cell_digits[i] = spawn_text(
                app,
                TextSpec {
                    x: GRID_CENTER_X,
                    y: GRID_CENTER_Y,
                    size: 52.0,
                    color: NokiaPalette::GIVEN_TEXT,
                    align: TextAlign::Center,
                    initial: "",
                    reserve: 4,
                },
            );
            cell_notes[i] = spawn_text(
                app,
                TextSpec {
                    x: GRID_CENTER_X,
                    y: GRID_CENTER_Y,
                    size: 22.0,
                    color: NokiaPalette::NOTE_TEXT,
                    align: TextAlign::Center,
                    initial: "",
                    reserve: 24,
                },
            );
        }

        Self {
            header_title,
            difficulty_label,
            grid_frame,
            cells,
            dividers,
            pause_overlay,
            pause_overlay_text,
            pause_btn,
            pause_text,
            toast_bg,
            toast_text,
            check_btn,
            check_text,
            timer_box,
            timer_text,
            back_btn,
            back_text,
            undo_btn,
            undo_text,
            erase_btn,
            erase_text,
            notes_btn,
            notes_text,
            numpad_btns,
            numpad_texts,
            cell_digits,
            cell_notes,
        }
    }

    /// Synchronizes all ECS transforms, shapes, and pre-reserved strings with zero allocations.
    pub fn sync(&self, app: &mut GameApp, state: GridViewState<'_>) {
        let board = state.board;
        let selected_cell = state.selected_cell;
        let notes_mode = state.notes_mode;
        let paused = state.paused;
        let elapsed_secs = state.elapsed_secs;
        let toast_kind = state.toast_kind;

        let difficulty = board.difficulty;
        let size = board.grid_size();
        let cell_count = board.cell_count();
        let cell_side = GRID_SIDE / size as f32;

        // Header title & difficulty label.
        if let Some(entity) = app.entity(self.header_title)
            && let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
        {
            text.text.clear();
            let _ = write!(text.text, "SUDOKU #{}/100", board.puzzle_index + 1);
        }
        if let Some(entity) = app.entity(self.difficulty_label)
            && let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
        {
            text.text.clear();
            let label = match difficulty {
                Difficulty::Easy => "EASY 6X6",
                Difficulty::Normal => "NORMAL 9X9",
                Difficulty::Hard => "HARD 9X9",
                Difficulty::Endless => "ENDLESS 9X9",
            };
            text.text.push_str(label);
        }

        // Pause button & grid privacy cover.
        if let Some(entity) = app.entity(self.pause_text)
            && let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
        {
            text.text.clear();
            text.text.push_str(if paused { ">" } else { "||" });
        }
        set_shape_visible(app, self.pause_overlay, paused);
        set_text_visible(app, self.pause_overlay_text, paused);

        // Selected cell coordinates / digit for subtle peer & same-digit highlights.
        let sel_rc = selected_cell.and_then(|idx| board.row_col(idx));
        let sel_box = sel_rc.map(|(r, c)| board.box_index(r, c));
        let sel_val = selected_cell.map_or(0, |idx| board.cell_value(idx));

        let digit_size = if size == 6 { 76.0 } else { 52.0 };
        let note_size = if size == 6 { 32.0 } else { 22.0 };
        let note_lines = if size == 6 { 2 } else { 3 };

        // Update 81 grid cells, digits, and notes.
        for idx in 0..MAX_CELLS {
            if idx >= cell_count || paused {
                set_shape_visible(app, self.cells[idx], false);
                set_text_visible(app, self.cell_digits[idx], false);
                set_text_visible(app, self.cell_notes[idx], false);
                continue;
            }

            let (row, col) = board.row_col(idx).unwrap();
            let rect = cell_rect(difficulty, row, col);
            let is_selected = selected_cell == Some(idx);
            let is_error = board.is_error_flagged(idx);
            let is_given = board.is_given(idx);
            let val = board.cell_value(idx);

            let is_peer = if let Some((sr, sc)) = sel_rc {
                let b = board.box_index(row, col);
                !is_selected
                    && (row == sr
                        || col == sc
                        || Some(b) == sel_box
                        || (sel_val != 0 && val == sel_val))
            } else {
                false
            };

            let (fill, border, border_width) = if is_error {
                (NokiaPalette::ERROR_FILL, NokiaPalette::ERROR_BORDER, 6.0)
            } else if is_selected {
                (
                    NokiaPalette::SELECTED_FILL,
                    NokiaPalette::SELECTED_BORDER,
                    6.0,
                )
            } else if is_given {
                (NokiaPalette::GIVEN_FILL, NokiaPalette::CELL_BORDER, 1.5)
            } else if is_peer {
                (NokiaPalette::PEER_FILL, NokiaPalette::CELL_BORDER, 1.5)
            } else {
                (NokiaPalette::USER_FILL, NokiaPalette::CELL_BORDER, 1.5)
            };

            if let Some(entity) = app.entity(self.cells[idx]) {
                if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                    t.x = rect.cx;
                    t.y = rect.cy;
                    t.scale_x = 1.0;
                    t.scale_y = 1.0;
                }
                if let Ok(mut s) = app.world_mut().world_mut().get::<&mut ShapeSdf>(entity) {
                    s.size = [cell_side, cell_side];
                    s.corner_radius = 2.0;
                    s.fill = fill;
                    s.border = border;
                    s.border_width = border_width;
                }
            }

            // Main digit vs mini-grid notes.
            if val != 0 {
                if let Some(entity) = app.entity(self.cell_digits[idx]) {
                    if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                        t.x = rect.cx;
                        t.y = baseline_y_single(rect.cy, digit_size);
                    }
                    if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                        text.size = digit_size;
                        text.color = if is_error {
                            NokiaPalette::ERROR_TEXT
                        } else if is_selected {
                            NokiaPalette::SELECTED_TEXT
                        } else if is_given {
                            NokiaPalette::GIVEN_TEXT
                        } else {
                            NokiaPalette::USER_TEXT
                        };
                        text.text.clear();
                        let _ = write!(text.text, "{val}");
                    }
                }
                set_text_visible(app, self.cell_notes[idx], false);
            } else {
                set_text_visible(app, self.cell_digits[idx], false);
                let mask = board.note_mask(idx);
                if mask != 0 {
                    if let Some(entity) = app.entity(self.cell_notes[idx]) {
                        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity)
                        {
                            t.x = rect.cx;
                            t.y = baseline_y_multiline(rect.cy, note_size, note_lines);
                        }
                        if let Ok(mut text) =
                            app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
                        {
                            text.size = note_size;
                            text.color = if is_selected {
                                NokiaPalette::SELECTED_NOTE_TEXT
                            } else {
                                NokiaPalette::NOTE_TEXT
                            };
                            format_notes_into(difficulty, mask, &mut text.text);
                        }
                    }
                } else {
                    set_text_visible(app, self.cell_notes[idx], false);
                }
            }
        }

        // Update sub-box dividers.
        sync_dividers(app, &self.dividers, difficulty, paused);

        // Toast strip.
        sync_toast(app, self.toast_bg, self.toast_text, toast_kind);

        // Timer display (`MM:SS`).
        if let Some(entity) = app.entity(self.timer_text)
            && let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
        {
            text.text.clear();
            let mins = (elapsed_secs / 60).min(99);
            let secs = elapsed_secs % 60;
            let _ = write!(text.text, "{mins:02}:{secs:02}");
        }

        // Notes toggle visual state (high-contrast inverted highlight when active).
        let (n_fill, n_border, n_text) = if notes_mode {
            (
                NokiaPalette::BTN_ACTIVE_FILL,
                NokiaPalette::BTN_ACTIVE_BORDER,
                NokiaPalette::BTN_ACTIVE_TEXT,
            )
        } else {
            (
                NokiaPalette::BTN_FILL,
                NokiaPalette::BTN_BORDER,
                NokiaPalette::BTN_TEXT,
            )
        };
        if let Some(entity) = app.entity(self.notes_btn)
            && let Ok(mut s) = app.world_mut().world_mut().get::<&mut ShapeSdf>(entity)
        {
            s.fill = n_fill;
            s.border = n_border;
        }
        if let Some(entity) = app.entity(self.notes_text)
            && let Ok(mut t) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
        {
            t.color = n_text;
        }

        // Dynamic numpad (`1..=6` on 6x6, `1..=9` on 9x9).
        for i in 0..9 {
            let digit = (i + 1) as u8;
            if let Some(rect) = numpad_rect(difficulty, digit) {
                if let Some(entity) = app.entity(self.numpad_btns[i]) {
                    if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                        t.x = rect.cx;
                        t.y = rect.cy;
                        t.scale_x = 1.0;
                        t.scale_y = 1.0;
                    }
                    if let Ok(mut s) = app.world_mut().world_mut().get::<&mut ShapeSdf>(entity) {
                        s.size = [rect.w, rect.h];
                    }
                }
                if let Some(entity) = app.entity(self.numpad_texts[i]) {
                    if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                        t.x = rect.cx;
                        t.y = baseline_y_single(rect.cy, 46.0);
                    }
                    if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                        text.color = NokiaPalette::BTN_TEXT;
                    }
                }
            } else {
                set_shape_visible(app, self.numpad_btns[i], false);
                set_text_visible(app, self.numpad_texts[i], false);
            }
        }
    }
}

fn format_notes_into(difficulty: Difficulty, mask: u16, out: &mut String) {
    out.clear();
    let (rows, cols) = match difficulty {
        Difficulty::Easy => (2usize, 3usize),
        Difficulty::Normal | Difficulty::Hard | Difficulty::Endless => (3usize, 3usize),
    };
    for r in 0..rows {
        if r > 0 {
            out.push('\n');
        }
        for c in 0..cols {
            if c > 0 {
                out.push(' ');
            }
            let digit = (r * cols + c + 1) as u8;
            if (mask & Board::digit_bit(digit)) != 0 {
                out.push((b'0' + digit) as char);
            } else {
                out.push(' ');
            }
        }
    }
}

fn sync_dividers(
    app: &mut GameApp,
    dividers: &[StableId; 4],
    difficulty: Difficulty,
    paused: bool,
) {
    if paused {
        for &id in dividers {
            set_shape_visible(app, id, false);
        }
        return;
    }
    let size = difficulty.grid_size();
    let (box_rows, box_cols) = difficulty.box_dims();
    let cell_side = GRID_SIDE / size as f32;

    let mut used = 0usize;
    // Vertical box dividers (`box_cols`, `2 * box_cols`, ...).
    let mut c = box_cols;
    while c < size && used < 4 {
        let x = GRID_LEFT + c as f32 * cell_side;
        set_divider(
            app,
            dividers[used],
            x,
            GRID_CENTER_Y,
            SUBBOX_DIVIDER_WIDTH,
            GRID_SIDE,
        );
        used += 1;
        c += box_cols;
    }
    // Horizontal box dividers (`box_rows`, `2 * box_rows`, ...).
    let mut r = box_rows;
    while r < size && used < 4 {
        let y = GRID_TOP + r as f32 * cell_side;
        set_divider(
            app,
            dividers[used],
            GRID_CENTER_X,
            y,
            GRID_SIDE,
            SUBBOX_DIVIDER_WIDTH,
        );
        used += 1;
        r += box_rows;
    }
    for &id in &dividers[used..] {
        set_shape_visible(app, id, false);
    }
}

fn set_divider(app: &mut GameApp, id: StableId, cx: f32, cy: f32, w: f32, h: f32) {
    if let Some(entity) = app.entity(id) {
        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
            t.x = cx;
            t.y = cy;
            t.scale_x = 1.0;
            t.scale_y = 1.0;
        }
        if let Ok(mut s) = app.world_mut().world_mut().get::<&mut ShapeSdf>(entity) {
            s.size = [w, h];
        }
    }
}

fn sync_toast(app: &mut GameApp, bg_id: StableId, text_id: StableId, kind: ToastKind) {
    if kind == ToastKind::None {
        set_shape_visible(app, bg_id, false);
        set_text_visible(app, text_id, false);
        return;
    }
    let (fill, border) = match kind {
        ToastKind::Errors(_) => (NokiaPalette::TOAST_ERR_FILL, NokiaPalette::TOAST_ERR_BORDER),
        _ => (
            NokiaPalette::TOAST_INFO_FILL,
            NokiaPalette::TOAST_INFO_BORDER,
        ),
    };
    if let Some(entity) = app.entity(bg_id) {
        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
            t.scale_x = 1.0;
            t.scale_y = 1.0;
        }
        if let Ok(mut s) = app.world_mut().world_mut().get::<&mut ShapeSdf>(entity) {
            s.fill = fill;
            s.border = border;
        }
    }
    if let Some(entity) = app.entity(text_id)
        && let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
    {
        text.color = NokiaPalette::BTN_TEXT;
        text.text.clear();
        match kind {
            ToastKind::None => {}
            ToastKind::ValidIncomplete => {
                text.text.push_str("LOOKS GOOD SO FAR!");
            }
            ToastKind::Errors(n) => {
                let _ = write!(text.text, "{n} WRONG CELL(S) HIGHLIGHTED");
            }
            ToastKind::Won => {
                text.text.push_str("PUZZLE CLEARED!");
            }
            ToastKind::Paused => {
                text.text.push_str("PAUSED");
            }
            ToastKind::ModeSwitched(diff) => {
                let label = match diff {
                    Difficulty::Easy => "SWITCHED TO EASY 6X6",
                    Difficulty::Normal => "SWITCHED TO NORMAL 9X9",
                    Difficulty::Hard => "SWITCHED TO HARD 9X9",
                    Difficulty::Endless => "SWITCHED TO ENDLESS 9X9",
                };
                text.text.push_str(label);
            }
        }
    }
}

fn set_shape_visible(app: &mut GameApp, id: StableId, visible: bool) {
    let scale = if visible { 1.0 } else { 0.0 };
    if let Some(entity) = app.entity(id)
        && let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity)
    {
        t.scale_x = scale;
        t.scale_y = scale;
    }
}

fn set_text_visible(app: &mut GameApp, id: StableId, visible: bool) {
    if let Some(entity) = app.entity(id)
        && let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
    {
        if visible {
            text.color[3] = 1.0;
        } else {
            text.text.clear();
            text.color[3] = 0.0;
        }
    }
}
