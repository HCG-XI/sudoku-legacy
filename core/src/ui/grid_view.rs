//! 2D Sudoku grid, menu screens, theme application, and zero-allocation ECS entity pools.

use std::fmt::Write as _;

use mp_runtime::prelude::*;
use mp_schema::{ShapeKind, ShapeSdf, TextAlign, TextMsdf, Transform};

use crate::game::{Board, Difficulty, MAX_CELLS, PUZZLES_PER_DIFFICULTY};
use crate::state::{SaveData, Screen, VictoryInfo};
use crate::ui::theme::{PIXEL_FONT_REF, ThemeId, ThemePalette};

/// Canvas reference size in logical pixels (`1080x2400` portrait).
pub const CANVAS_WIDTH: f32 = 1080.0;
pub const CANVAS_HEIGHT: f32 = 2400.0;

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

// --- Gameplay HUD Rects ---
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

// --- Menu & Overlay Rects ---
pub const MENU_BTN_WIDTH: f32 = 820.0;
pub const MENU_BTN_HEIGHT: f32 = 148.0;
pub const MENU_BACK_RECT: Rect = Rect::new(540.0, 1520.0, 520.0, 120.0);
pub const HOWTO_CARD_RECT: Rect = Rect::new(540.0, 940.0, 900.0, 820.0);
pub const SETTINGS_BACK_RECT: Rect = Rect::new(540.0, 1600.0, 520.0, 112.0);
pub const PURE_CLASSIC_INFO_RECT: Rect = Rect::new(906.0, 1020.0, 108.0, 108.0);
pub const PURE_CLASSIC_POPUP_RECT: Rect = Rect::new(540.0, 1848.0, 840.0, 210.0);
pub const MENU_TOAST_RECT: Rect = Rect::new(540.0, 1744.0, 840.0, 74.0);
pub const PAUSE_RESUME_RECT: Rect = Rect::new(540.0, 742.0, 560.0, 124.0);
pub const PAUSE_MENU_RECT: Rect = Rect::new(540.0, 906.0, 560.0, 124.0);
pub const VICTORY_CARD_RECT: Rect = Rect::new(540.0, 840.0, 880.0, 600.0);
pub const VICTORY_NEXT_RECT: Rect = Rect::new(540.0, 1276.0, 720.0, 134.0);
pub const VICTORY_MENU_RECT: Rect = Rect::new(540.0, 1448.0, 720.0, 134.0);

/// Returns the Main Menu button rectangle for `index` in `0..4`.
pub const fn main_menu_btn_rect(index: usize) -> Rect {
    Rect::new(
        540.0,
        740.0 + index as f32 * 196.0,
        MENU_BTN_WIDTH,
        MENU_BTN_HEIGHT,
    )
}

/// Returns the Difficulty Select button rectangle for `index` in `0..4`.
pub const fn diff_btn_rect(index: usize) -> Rect {
    Rect::new(540.0, 680.0 + index as f32 * 196.0, 840.0, 150.0)
}

/// Returns the Settings action button rectangle for `index` in `0..6`.
/// Slots 0..2 sit above the theme chip row; slots 2..6 sit below it.
pub const fn settings_btn_rect(index: usize) -> Rect {
    let (cx, w, cy) = match index {
        0 => (540.0, 840.0, 580.0),
        1 => (540.0, 840.0, 714.0),
        2 => (478.0, 716.0, 1020.0),
        3 => (540.0, 840.0, 1154.0),
        4 => (540.0, 840.0, 1288.0),
        _ => (540.0, 840.0, 1422.0),
    };
    Rect::new(cx, cy, w, 108.0)
}

/// Returns the Settings theme selector chip rectangle for `index` in `0..3`.
pub const fn theme_chip_rect(index: usize) -> Rect {
    let cx = match index {
        0 => 252.0,
        1 => 540.0,
        _ => 828.0,
    };
    Rect::new(cx, 867.0, 264.0, 114.0)
}

/// Returns the bounding [`Rect`] of numpad key `digit` (`1..=max_digit`) for `difficulty`.
pub fn numpad_rect(difficulty: Difficulty, digit: u8) -> Option<Rect> {
    if digit == 0 || digit > difficulty.max_digit() {
        return None;
    }
    let idx = (digit - 1) as usize;
    match difficulty {
        Difficulty::Easy => {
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

/// Toast notification state rendered below the Sudoku grid or on Settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    None,
    ValidIncomplete,
    Errors(u8),
    Won,
    Paused,
    ModeSwitched(Difficulty),
    ComingSoon(&'static str),
    Info(&'static str),
}

/// Preallocated ECS entity pools for both Gameplay and Menu screens.
///
/// `ShapeSdf` entities always emit `z_layer = 0.0` in MindPalace, so draw order among
/// shapes follows ascending `StableId`: background -> frame -> cells -> dividers -> overlays/menus.
#[derive(Clone, Copy, Debug)]
pub struct AllViewEntities {
    pub bg_panel: StableId,
    pub grid: GridViewEntities,
    pub menu: MenuViewEntities,
}

/// Preallocated ECS entity IDs for the Sudoku gameplay HUD and 81-cell grid.
#[derive(Clone, Copy, Debug)]
pub struct GridViewEntities {
    pub header_title: StableId,
    pub difficulty_label: StableId,
    pub grid_frame: StableId,
    pub cells: [StableId; MAX_CELLS],
    pub dividers: [StableId; 4],
    pub pause_overlay: StableId,
    pub pause_overlay_text: StableId,
    pub pause_resume_btn: StableId,
    pub pause_resume_text: StableId,
    pub pause_menu_btn: StableId,
    pub pause_menu_text: StableId,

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

/// Preallocated ECS entity IDs for Menu, Difficulty Select, HowToPlay, Settings, and Victory.
#[derive(Clone, Copy, Debug)]
pub struct MenuViewEntities {
    pub title_text: StableId,
    pub subtitle_text: StableId,
    pub card_bg: StableId,
    pub card_body_text: StableId,
    pub buttons: [StableId; 7],
    pub btn_labels: [StableId; 7],
    pub btn_badges: [StableId; 7],
    pub theme_chips: [StableId; 3],
    pub theme_chip_texts: [StableId; 3],
    pub toast_bg: StableId,
    pub toast_text: StableId,
    pub pure_classic_info_btn: StableId,
    pub pure_classic_info_text: StableId,
    pub pure_classic_popup_bg: StableId,
    pub pure_classic_popup_text: StableId,
}

/// Full view parameters passed to [`AllViewEntities::sync`].
#[derive(Clone, Copy, Debug)]
pub struct AppViewState<'a> {
    pub screen: Screen,
    pub save: &'a SaveData,
    pub board: &'a Board,
    pub selected_cell: Option<usize>,
    pub notes_mode: bool,
    pub paused: bool,
    pub elapsed_secs: u64,
    pub toast_kind: ToastKind,
    pub victory_info: Option<VictoryInfo>,
    pub pure_classic_info_open: bool,
}

struct TextSpec<'a> {
    x: f32,
    y: f32,
    size: f32,
    color: [f32; 4],
    align: TextAlign,
    max_width: Option<f32>,
    initial: &'a str,
    reserve: usize,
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

fn spawn_text(app: &mut GameApp, spec: TextSpec<'_>) -> StableId {
    let (id, entity) = app.spawn();
    let mut font = String::with_capacity(64);
    font.push_str(PIXEL_FONT_REF);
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
                font,
                text,
                size: spec.size,
                color: spec.color,
                z_layer: 10.0,
                max_width: spec.max_width,
                align: spec.align,
            },
        ),
    );
    id
}

impl AllViewEntities {
    /// Spawns every UI and Grid entity once during initialization with pre-reserved capacities.
    pub fn spawn_all(app: &mut GameApp) -> Self {
        let palette = ThemePalette::for_theme(ThemeId::RetroNokia);
        let bg_panel = spawn_rect(
            app,
            Rect::new(
                CANVAS_WIDTH * 0.5,
                CANVAS_HEIGHT * 0.5,
                CANVAS_WIDTH,
                CANVAS_HEIGHT,
            ),
            0.0,
            palette.background,
            palette.background,
            0.0,
        );
        let grid = GridViewEntities::spawn_all(app, palette);
        let menu = MenuViewEntities::spawn_all(app, palette);
        Self {
            bg_panel,
            grid,
            menu,
        }
    }

    /// Synchronizes background, active screen (`Gameplay` or menu), theme, and text buffers.
    pub fn sync(&self, app: &mut GameApp, state: AppViewState<'_>) {
        let palette = ThemePalette::for_theme(state.save.settings.theme);

        if let Some(entity) = app.entity(self.bg_panel)
            && let Ok(mut s) = app.world_mut().world_mut().get::<&mut ShapeSdf>(entity)
        {
            s.fill = palette.background;
            s.border = palette.background;
        }

        if state.screen == Screen::Gameplay {
            self.menu.hide_all(app);
            self.grid.sync(app, &state, palette);
        } else {
            self.grid.hide_all(app);
            self.menu.sync(app, &state, palette);
        }
    }
}

impl GridViewEntities {
    fn spawn_all(app: &mut GameApp, palette: &ThemePalette) -> Self {
        let header_title = app.find_named("header_title").unwrap_or_else(|| {
            spawn_text(
                app,
                TextSpec {
                    x: 54.0,
                    y: palette.baseline_y_single(192.0, 34.0),
                    size: 34.0,
                    color: palette.btn_text,
                    align: TextAlign::Left,
                    max_width: None,
                    initial: "SUDOKU # 1/100",
                    reserve: 48,
                },
            )
        });
        if let Some(entity) = app.entity(header_title) {
            if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                t.x = 54.0;
                t.y = palette.baseline_y_single(192.0, 34.0);
            }
            if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                reserve_string(&mut text.text, 48);
                reserve_string(&mut text.font, 64);
            }
        }

        let difficulty_label = spawn_text(
            app,
            TextSpec {
                x: 888.0,
                y: palette.baseline_y_single(192.0, 26.0),
                size: 26.0,
                color: palette.user_text,
                align: TextAlign::Right,
                max_width: None,
                initial: "NORMAL 9X9",
                reserve: 24,
            },
        );

        let grid_frame = spawn_rect(
            app,
            Rect::new(
                GRID_CENTER_X,
                GRID_CENTER_Y,
                GRID_SIDE + OUTER_BORDER_WIDTH * 2.0,
                GRID_SIDE + OUTER_BORDER_WIDTH * 2.0,
            ),
            12.0,
            palette.frame_fill,
            palette.frame_border,
            OUTER_BORDER_WIDTH,
        );

        let mut cells = [StableId(0); MAX_CELLS];
        for slot in &mut cells {
            *slot = spawn_rect(
                app,
                Rect::new(GRID_CENTER_X, GRID_CENTER_Y, 108.0, 108.0),
                4.0,
                palette.user_fill,
                palette.cell_border,
                1.5,
            );
        }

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
                palette.divider,
                palette.divider,
                0.0,
            );
        }

        let pause_overlay = spawn_rect(
            app,
            Rect::new(GRID_CENTER_X, GRID_CENTER_Y, GRID_SIDE, GRID_SIDE),
            10.0,
            palette.pause_fill,
            palette.frame_border,
            6.0,
        );
        let pause_overlay_text = spawn_text(
            app,
            TextSpec {
                x: GRID_CENTER_X,
                y: palette.baseline_y_single(560.0, 48.0),
                size: 48.0,
                color: palette.btn_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "PAUSED",
                reserve: 24,
            },
        );
        // Spawned AFTER `pause_overlay` so ShapeSdf draw order places them cleanly on top.
        let pause_resume_btn = spawn_rect(
            app,
            PAUSE_RESUME_RECT,
            14.0,
            palette.btn_active_fill,
            palette.btn_active_border,
            4.0,
        );
        let pause_resume_text = spawn_text(
            app,
            TextSpec {
                x: PAUSE_RESUME_RECT.cx,
                y: palette.baseline_y_single(PAUSE_RESUME_RECT.cy, 34.0),
                size: 34.0,
                color: palette.btn_active_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "RESUME",
                reserve: 16,
            },
        );
        let pause_menu_btn = spawn_rect(
            app,
            PAUSE_MENU_RECT,
            14.0,
            palette.btn_fill,
            palette.btn_border,
            4.0,
        );
        let pause_menu_text = spawn_text(
            app,
            TextSpec {
                x: PAUSE_MENU_RECT.cx,
                y: palette.baseline_y_single(PAUSE_MENU_RECT.cy, 34.0),
                size: 34.0,
                color: palette.btn_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "MAIN MENU",
                reserve: 16,
            },
        );

        let pause_btn = spawn_rect(
            app,
            PAUSE_RECT,
            12.0,
            palette.btn_fill,
            palette.btn_border,
            4.0,
        );
        let pause_text = spawn_text(
            app,
            TextSpec {
                x: PAUSE_RECT.cx,
                y: palette.baseline_y_single(PAUSE_RECT.cy, 30.0),
                size: 30.0,
                color: palette.btn_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "||",
                reserve: 8,
            },
        );

        let toast_bg = spawn_rect(
            app,
            TOAST_RECT,
            12.0,
            palette.toast_info_fill,
            palette.toast_info_border,
            3.0,
        );
        let toast_text = spawn_text(
            app,
            TextSpec {
                x: TOAST_RECT.cx,
                y: palette.baseline_y_single(TOAST_RECT.cy, 26.0),
                size: 26.0,
                color: palette.btn_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "",
                reserve: 64,
            },
        );

        let check_btn = spawn_rect(
            app,
            CHECK_RECT,
            14.0,
            palette.btn_fill,
            palette.btn_border,
            4.0,
        );
        let check_text = spawn_text(
            app,
            TextSpec {
                x: CHECK_RECT.cx,
                y: palette.baseline_y_single(CHECK_RECT.cy, 30.0),
                size: 30.0,
                color: palette.btn_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "CHECK",
                reserve: 16,
            },
        );

        let timer_box = spawn_rect(
            app,
            TIMER_RECT,
            14.0,
            palette.timer_fill,
            palette.timer_border,
            3.0,
        );
        let timer_text = spawn_text(
            app,
            TextSpec {
                x: TIMER_RECT.cx,
                y: palette.baseline_y_single(TIMER_RECT.cy, 32.0),
                size: 32.0,
                color: palette.given_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "00:00",
                reserve: 16,
            },
        );

        let back_btn = spawn_rect(
            app,
            BACK_RECT,
            14.0,
            palette.btn_fill,
            palette.btn_border,
            4.0,
        );
        let back_text = spawn_text(
            app,
            TextSpec {
                x: BACK_RECT.cx,
                y: palette.baseline_y_single(BACK_RECT.cy, 30.0),
                size: 30.0,
                color: palette.btn_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "BACK",
                reserve: 16,
            },
        );

        let undo_btn = spawn_rect(
            app,
            UNDO_RECT,
            14.0,
            palette.btn_fill,
            palette.btn_border,
            4.0,
        );
        let undo_text = spawn_text(
            app,
            TextSpec {
                x: UNDO_RECT.cx,
                y: palette.baseline_y_single(UNDO_RECT.cy, 28.0),
                size: 28.0,
                color: palette.btn_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "UNDO",
                reserve: 16,
            },
        );

        let erase_btn = spawn_rect(
            app,
            ERASE_RECT,
            14.0,
            palette.btn_fill,
            palette.btn_border,
            4.0,
        );
        let erase_text = spawn_text(
            app,
            TextSpec {
                x: ERASE_RECT.cx,
                y: palette.baseline_y_single(ERASE_RECT.cy, 28.0),
                size: 28.0,
                color: palette.btn_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "ERASE",
                reserve: 16,
            },
        );

        let notes_btn = spawn_rect(
            app,
            NOTES_RECT,
            14.0,
            palette.btn_fill,
            palette.btn_border,
            4.0,
        );
        let notes_text = spawn_text(
            app,
            TextSpec {
                x: NOTES_RECT.cx,
                y: palette.baseline_y_single(NOTES_RECT.cy, 28.0),
                size: 28.0,
                color: palette.btn_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "NOTES",
                reserve: 16,
            },
        );

        let mut numpad_btns = [StableId(0); 9];
        let mut numpad_texts = [StableId(0); 9];
        for i in 0..9 {
            let rect = numpad_rect(Difficulty::Normal, (i + 1) as u8).unwrap();
            numpad_btns[i] = spawn_rect(app, rect, 16.0, palette.btn_fill, palette.btn_border, 4.0);
            let mut label = String::with_capacity(4);
            let _ = write!(label, "{}", i + 1);
            numpad_texts[i] = spawn_text(
                app,
                TextSpec {
                    x: rect.cx,
                    y: palette.baseline_y_single(rect.cy, 46.0),
                    size: 46.0,
                    color: palette.btn_text,
                    align: TextAlign::Center,
                    max_width: None,
                    initial: &label,
                    reserve: 4,
                },
            );
        }

        let mut cell_digits = [StableId(0); MAX_CELLS];
        let mut cell_notes = [StableId(0); MAX_CELLS];
        for i in 0..MAX_CELLS {
            cell_digits[i] = spawn_text(
                app,
                TextSpec {
                    x: GRID_CENTER_X,
                    y: GRID_CENTER_Y,
                    size: 52.0,
                    color: palette.given_text,
                    align: TextAlign::Center,
                    max_width: None,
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
                    color: palette.note_text,
                    align: TextAlign::Center,
                    max_width: None,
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
            pause_resume_btn,
            pause_resume_text,
            pause_menu_btn,
            pause_menu_text,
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

    fn hide_all(&self, app: &mut GameApp) {
        set_text_alpha(app, self.header_title, 0.0);
        set_text_alpha(app, self.difficulty_label, 0.0);
        set_shape_visible(app, self.grid_frame, false);
        for &id in &self.cells {
            set_shape_visible(app, id, false);
        }
        for &id in &self.dividers {
            set_shape_visible(app, id, false);
        }
        set_shape_visible(app, self.pause_overlay, false);
        set_text_alpha(app, self.pause_overlay_text, 0.0);
        set_shape_visible(app, self.pause_resume_btn, false);
        set_text_alpha(app, self.pause_resume_text, 0.0);
        set_shape_visible(app, self.pause_menu_btn, false);
        set_text_alpha(app, self.pause_menu_text, 0.0);
        set_shape_visible(app, self.pause_btn, false);
        set_text_alpha(app, self.pause_text, 0.0);
        set_shape_visible(app, self.toast_bg, false);
        set_text_alpha(app, self.toast_text, 0.0);
        set_shape_visible(app, self.check_btn, false);
        set_text_alpha(app, self.check_text, 0.0);
        set_shape_visible(app, self.timer_box, false);
        set_text_alpha(app, self.timer_text, 0.0);
        set_shape_visible(app, self.back_btn, false);
        set_text_alpha(app, self.back_text, 0.0);
        set_shape_visible(app, self.undo_btn, false);
        set_text_alpha(app, self.undo_text, 0.0);
        set_shape_visible(app, self.erase_btn, false);
        set_text_alpha(app, self.erase_text, 0.0);
        set_shape_visible(app, self.notes_btn, false);
        set_text_alpha(app, self.notes_text, 0.0);
        for i in 0..9 {
            set_shape_visible(app, self.numpad_btns[i], false);
            set_text_alpha(app, self.numpad_texts[i], 0.0);
        }
        for i in 0..MAX_CELLS {
            set_text_alpha(app, self.cell_digits[i], 0.0);
            set_text_alpha(app, self.cell_notes[i], 0.0);
        }
    }

    fn sync(&self, app: &mut GameApp, state: &AppViewState<'_>, palette: &ThemePalette) {
        let board = state.board;
        let selected_cell = state.selected_cell;
        let notes_mode = state.notes_mode;
        let paused = state.paused;
        let elapsed_secs = state.elapsed_secs;
        let toast_kind = state.toast_kind;
        let pure_classic = state.save.settings.pure_classic;

        let difficulty = board.difficulty;
        let size = board.grid_size();
        let cell_count = board.cell_count();
        let cell_side = GRID_SIDE / size as f32;

        // Grid outer frame.
        set_shape_style(
            app,
            self.grid_frame,
            true,
            palette.frame_fill,
            palette.frame_border,
        );

        // Header title & difficulty label.
        if let Some(entity) = app.entity(self.header_title) {
            if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                t.x = 54.0;
                t.y = palette.baseline_y_single(192.0, 34.0);
            }
            if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                apply_font(&mut text.font, palette.font_ref);
                text.color = palette.title_text;
                text.text.clear();
                if difficulty == Difficulty::Endless {
                    let _ = write!(text.text, "ENDLESS #{}", board.puzzle_index + 1);
                } else {
                    let _ = write!(text.text, "SUDOKU #{}/100", board.puzzle_index + 1);
                }
            }
        }
        if let Some(entity) = app.entity(self.difficulty_label) {
            if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                t.x = 888.0;
                t.y = palette.baseline_y_single(192.0, 26.0);
            }
            if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                apply_font(&mut text.font, palette.font_ref);
                text.color = palette.subtitle_text;
                text.text.clear();
                let label = match difficulty {
                    Difficulty::Easy => "EASY 6X6",
                    Difficulty::Normal => "NORMAL 9X9",
                    Difficulty::Hard => "HARD 9X9",
                    Difficulty::Endless => "ENDLESS 9X9",
                };
                text.text.push_str(label);
            }
        }

        // Pause button & grid privacy cover.
        set_shape_style(
            app,
            self.pause_btn,
            true,
            palette.btn_fill,
            palette.btn_border,
        );
        if let Some(entity) = app.entity(self.pause_text) {
            if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                t.y = palette.baseline_y_single(PAUSE_RECT.cy, 30.0);
            }
            if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                apply_font(&mut text.font, palette.font_ref);
                text.color = palette.btn_text;
                text.text.clear();
                text.text.push_str(if paused { ">" } else { "||" });
            }
        }
        set_shape_style(
            app,
            self.pause_overlay,
            paused,
            palette.pause_fill,
            palette.frame_border,
        );
        if let Some(entity) = app.entity(self.pause_overlay_text) {
            if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                t.y = palette.baseline_y_single(560.0, 48.0);
            }
            if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                apply_font(&mut text.font, palette.font_ref);
                text.color = palette.title_text;
                text.color[3] = if paused { 1.0 } else { 0.0 };
            }
        }
        if paused {
            sync_button_text(
                app,
                self.pause_resume_btn,
                self.pause_resume_text,
                PAUSE_RESUME_RECT,
                34.0,
                palette.btn_active_fill,
                palette.btn_active_border,
                palette.btn_active_text,
                "RESUME",
                palette,
            );
            sync_button_text(
                app,
                self.pause_menu_btn,
                self.pause_menu_text,
                PAUSE_MENU_RECT,
                34.0,
                palette.btn_fill,
                palette.btn_border,
                palette.btn_text,
                "MAIN MENU",
                palette,
            );
        } else {
            set_shape_visible(app, self.pause_resume_btn, false);
            set_text_alpha(app, self.pause_resume_text, 0.0);
            set_shape_visible(app, self.pause_menu_btn, false);
            set_text_alpha(app, self.pause_menu_text, 0.0);
        }

        // Peer & same-digit highlights (disabled when Pure Classic Mode is ON).
        let sel_rc = if pure_classic {
            None
        } else {
            selected_cell.and_then(|idx| board.row_col(idx))
        };
        let sel_box = sel_rc.map(|(r, c)| board.box_index(r, c));
        let sel_val = if pure_classic {
            0
        } else {
            selected_cell.map_or(0, |idx| board.cell_value(idx))
        };

        let digit_size = if size == 6 { 76.0 } else { 52.0 };
        let note_size = if size == 6 { 32.0 } else { 22.0 };
        let note_lines = if size == 6 { 2 } else { 3 };

        for idx in 0..MAX_CELLS {
            if idx >= cell_count || paused {
                set_shape_visible(app, self.cells[idx], false);
                set_text_alpha(app, self.cell_digits[idx], 0.0);
                set_text_alpha(app, self.cell_notes[idx], 0.0);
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
                (palette.error_fill, palette.error_border, 6.0)
            } else if is_selected {
                (palette.selected_fill, palette.selected_border, 6.0)
            } else if is_given {
                (palette.given_fill, palette.cell_border, 1.5)
            } else if is_peer {
                (palette.peer_fill, palette.cell_border, 1.5)
            } else {
                (palette.user_fill, palette.cell_border, 1.5)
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

            if val != 0 {
                if let Some(entity) = app.entity(self.cell_digits[idx]) {
                    if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                        t.x = rect.cx;
                        t.y = palette.baseline_y_single(rect.cy, digit_size);
                    }
                    if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                        apply_font(&mut text.font, palette.font_ref);
                        text.size = digit_size;
                        text.color = if is_error {
                            palette.error_text
                        } else if is_selected {
                            palette.selected_text
                        } else if is_given {
                            palette.given_text
                        } else {
                            palette.user_text
                        };
                        text.text.clear();
                        let _ = write!(text.text, "{val}");
                    }
                }
                set_text_alpha(app, self.cell_notes[idx], 0.0);
            } else {
                set_text_alpha(app, self.cell_digits[idx], 0.0);
                let mask = board.note_mask(idx);
                if mask != 0 {
                    if let Some(entity) = app.entity(self.cell_notes[idx]) {
                        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity)
                        {
                            t.x = rect.cx;
                            t.y = palette.baseline_y_multiline(rect.cy, note_size, note_lines);
                        }
                        if let Ok(mut text) =
                            app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
                        {
                            apply_font(&mut text.font, palette.font_ref);
                            text.size = note_size;
                            text.color = if is_selected {
                                palette.selected_note_text
                            } else {
                                palette.note_text
                            };
                            format_notes_into(difficulty, mask, &mut text.text);
                        }
                    }
                } else {
                    set_text_alpha(app, self.cell_notes[idx], 0.0);
                }
            }
        }

        sync_dividers(app, &self.dividers, difficulty, paused, palette.divider);
        sync_toast(app, self.toast_bg, self.toast_text, toast_kind, palette);

        // Action Bar & Mini Toolbar.
        sync_button_text(
            app,
            self.check_btn,
            self.check_text,
            CHECK_RECT,
            30.0,
            palette.btn_fill,
            palette.btn_border,
            palette.btn_text,
            "CHECK",
            palette,
        );
        sync_button_text(
            app,
            self.back_btn,
            self.back_text,
            BACK_RECT,
            30.0,
            palette.btn_fill,
            palette.btn_border,
            palette.btn_text,
            "BACK",
            palette,
        );
        sync_button_text(
            app,
            self.undo_btn,
            self.undo_text,
            UNDO_RECT,
            28.0,
            palette.btn_fill,
            palette.btn_border,
            palette.btn_text,
            "UNDO",
            palette,
        );
        sync_button_text(
            app,
            self.erase_btn,
            self.erase_text,
            ERASE_RECT,
            28.0,
            palette.btn_fill,
            palette.btn_border,
            palette.btn_text,
            "ERASE",
            palette,
        );

        // Timer box (`MM:SS`).
        set_shape_style(
            app,
            self.timer_box,
            true,
            palette.timer_fill,
            palette.timer_border,
        );
        if let Some(entity) = app.entity(self.timer_text) {
            if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                t.y = palette.baseline_y_single(TIMER_RECT.cy, 32.0);
            }
            if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                apply_font(&mut text.font, palette.font_ref);
                text.color = palette.given_text;
                text.text.clear();
                let mins = (elapsed_secs / 60).min(99);
                let secs = elapsed_secs % 60;
                let _ = write!(text.text, "{mins:02}:{secs:02}");
            }
        }

        // Notes toggle button.
        let (n_fill, n_border, n_text) = if notes_mode {
            (
                palette.btn_active_fill,
                palette.btn_active_border,
                palette.btn_active_text,
            )
        } else {
            (palette.btn_fill, palette.btn_border, palette.btn_text)
        };
        sync_button_text(
            app,
            self.notes_btn,
            self.notes_text,
            NOTES_RECT,
            28.0,
            n_fill,
            n_border,
            n_text,
            "NOTES",
            palette,
        );

        // Dynamic numpad (`1..=6` on 6x6, `1..=9` on 9x9) — ALWAYS refreshes text & alpha!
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
                        s.fill = palette.btn_fill;
                        s.border = palette.btn_border;
                    }
                }
                if let Some(entity) = app.entity(self.numpad_texts[i]) {
                    if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                        t.x = rect.cx;
                        t.y = palette.baseline_y_single(rect.cy, 46.0);
                    }
                    if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                        apply_font(&mut text.font, palette.font_ref);
                        text.color = palette.btn_text;
                        text.text.clear();
                        let _ = write!(text.text, "{digit}");
                    }
                }
            } else {
                set_shape_visible(app, self.numpad_btns[i], false);
                set_text_alpha(app, self.numpad_texts[i], 0.0);
            }
        }
    }
}

impl MenuViewEntities {
    fn spawn_all(app: &mut GameApp, palette: &ThemePalette) -> Self {
        let title_text = spawn_text(
            app,
            TextSpec {
                x: 540.0,
                y: palette.baseline_y_single(310.0, 56.0),
                size: 56.0,
                color: palette.title_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "SUDOKU LEGACY",
                reserve: 48,
            },
        );
        let subtitle_text = spawn_text(
            app,
            TextSpec {
                x: 540.0,
                y: palette.baseline_y_single(402.0, 26.0),
                size: 26.0,
                color: palette.subtitle_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "",
                reserve: 64,
            },
        );
        let card_bg = spawn_rect(
            app,
            HOWTO_CARD_RECT,
            18.0,
            palette.card_fill,
            palette.card_border,
            4.0,
        );
        let card_body_text = spawn_text(
            app,
            TextSpec {
                x: 540.0,
                y: 620.0,
                size: 26.0,
                color: palette.btn_text,
                align: TextAlign::Left,
                max_width: Some(820.0),
                initial: "",
                reserve: 512,
            },
        );

        let mut buttons = [StableId(0); 7];
        let mut btn_labels = [StableId(0); 7];
        let mut btn_badges = [StableId(0); 7];
        for i in 0..7 {
            let rect = main_menu_btn_rect(i.min(3));
            buttons[i] = spawn_rect(app, rect, 16.0, palette.btn_fill, palette.btn_border, 4.0);
            btn_labels[i] = spawn_text(
                app,
                TextSpec {
                    x: rect.cx,
                    y: palette.baseline_y_single(rect.cy, 34.0),
                    size: 34.0,
                    color: palette.btn_text,
                    align: TextAlign::Center,
                    max_width: None,
                    initial: "",
                    reserve: 48,
                },
            );
            btn_badges[i] = spawn_text(
                app,
                TextSpec {
                    x: rect.cx + rect.w * 0.5 - 36.0,
                    y: palette.baseline_y_single(rect.cy, 24.0),
                    size: 24.0,
                    color: palette.subtitle_text,
                    align: TextAlign::Right,
                    max_width: None,
                    initial: "",
                    reserve: 32,
                },
            );
        }

        let mut theme_chips = [StableId(0); 3];
        let mut theme_chip_texts = [StableId(0); 3];
        for i in 0..3 {
            let rect = theme_chip_rect(i);
            theme_chips[i] = spawn_rect(app, rect, 14.0, palette.btn_fill, palette.btn_border, 4.0);
            theme_chip_texts[i] = spawn_text(
                app,
                TextSpec {
                    x: rect.cx,
                    y: palette.baseline_y_single(rect.cy, 28.0),
                    size: 28.0,
                    color: palette.btn_text,
                    align: TextAlign::Center,
                    max_width: None,
                    initial: ThemeId::from_u8(i as u8).short_label(),
                    reserve: 16,
                },
            );
        }

        let toast_bg = spawn_rect(
            app,
            MENU_TOAST_RECT,
            12.0,
            palette.toast_info_fill,
            palette.toast_info_border,
            3.0,
        );
        let toast_text = spawn_text(
            app,
            TextSpec {
                x: MENU_TOAST_RECT.cx,
                y: palette.baseline_y_single(MENU_TOAST_RECT.cy, 24.0),
                size: 24.0,
                color: palette.btn_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "",
                reserve: 64,
            },
        );
        let pure_classic_info_btn = spawn_rect(
            app,
            PURE_CLASSIC_INFO_RECT,
            16.0,
            palette.btn_fill,
            palette.btn_border,
            4.0,
        );
        let pure_classic_info_text = spawn_text(
            app,
            TextSpec {
                x: PURE_CLASSIC_INFO_RECT.cx,
                y: palette.baseline_y_single(PURE_CLASSIC_INFO_RECT.cy, 36.0),
                size: 36.0,
                color: palette.btn_text,
                align: TextAlign::Center,
                max_width: None,
                initial: "?",
                reserve: 8,
            },
        );
        let pure_classic_popup_bg = spawn_rect(
            app,
            PURE_CLASSIC_POPUP_RECT,
            14.0,
            palette.card_fill,
            palette.btn_active_border,
            4.0,
        );
        let pure_classic_popup_text = spawn_text(
            app,
            TextSpec {
                x: PURE_CLASSIC_POPUP_RECT.cx,
                y: PURE_CLASSIC_POPUP_RECT.cy - 44.0,
                size: 24.0,
                color: palette.btn_text,
                align: TextAlign::Center,
                max_width: Some(PURE_CLASSIC_POPUP_RECT.w - 80.0),
                initial: "",
                reserve: 192,
            },
        );

        Self {
            title_text,
            subtitle_text,
            card_bg,
            card_body_text,
            buttons,
            btn_labels,
            btn_badges,
            theme_chips,
            theme_chip_texts,
            toast_bg,
            toast_text,
            pure_classic_info_btn,
            pure_classic_info_text,
            pure_classic_popup_bg,
            pure_classic_popup_text,
        }
    }

    fn hide_all(&self, app: &mut GameApp) {
        set_text_alpha(app, self.title_text, 0.0);
        set_text_alpha(app, self.subtitle_text, 0.0);
        set_shape_visible(app, self.card_bg, false);
        set_text_alpha(app, self.card_body_text, 0.0);
        for i in 0..7 {
            set_shape_visible(app, self.buttons[i], false);
            set_text_alpha(app, self.btn_labels[i], 0.0);
            set_text_alpha(app, self.btn_badges[i], 0.0);
        }
        for i in 0..3 {
            set_shape_visible(app, self.theme_chips[i], false);
            set_text_alpha(app, self.theme_chip_texts[i], 0.0);
        }
        set_shape_visible(app, self.toast_bg, false);
        set_text_alpha(app, self.toast_text, 0.0);
        set_shape_visible(app, self.pure_classic_info_btn, false);
        set_text_alpha(app, self.pure_classic_info_text, 0.0);
        set_shape_visible(app, self.pure_classic_popup_bg, false);
        set_text_alpha(app, self.pure_classic_popup_text, 0.0);
    }

    fn sync(&self, app: &mut GameApp, state: &AppViewState<'_>, palette: &ThemePalette) {
        self.hide_all(app);
        let save = state.save;

        match state.screen {
            Screen::MainMenu => {
                set_menu_header(
                    app,
                    self.title_text,
                    self.subtitle_text,
                    "SUDOKU LEGACY",
                    palette,
                );
                if let Some(entity) = app.entity(self.subtitle_text)
                    && let Ok(mut t) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
                {
                    let _ = write!(
                        t.text,
                        "CLEARED: {}/300  |  {}",
                        save.progress.total_fixed_cleared(),
                        save.settings.theme.name()
                    );
                }

                let has_save = save.has_any_in_progress();
                set_menu_btn(
                    app,
                    self,
                    0,
                    main_menu_btn_rect(0),
                    has_save,
                    false,
                    "CONTINUE",
                    None,
                    palette,
                );
                set_menu_btn(
                    app,
                    self,
                    1,
                    main_menu_btn_rect(1),
                    true,
                    false,
                    "PLAY A NEW GAME",
                    None,
                    palette,
                );
                set_menu_btn(
                    app,
                    self,
                    2,
                    main_menu_btn_rect(2),
                    true,
                    false,
                    "HOW TO PLAY",
                    None,
                    palette,
                );
                set_menu_btn(
                    app,
                    self,
                    3,
                    main_menu_btn_rect(3),
                    true,
                    false,
                    "SETTINGS",
                    None,
                    palette,
                );
            }
            Screen::DifficultySelect { continue_only } => {
                let heading = if continue_only {
                    "CONTINUE GAME"
                } else {
                    "SELECT DIFFICULTY"
                };
                set_menu_header(app, self.title_text, self.subtitle_text, heading, palette);
                if let Some(entity) = app.entity(self.subtitle_text)
                    && let Ok(mut t) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
                {
                    if continue_only {
                        t.text.push_str("CHOOSE AN IN-PROGRESS PUZZLE");
                    } else {
                        let _ = write!(
                            t.text,
                            "TOTAL CLEARED: {}/300",
                            save.progress.total_fixed_cleared()
                        );
                    }
                }

                let tiers = [
                    (Difficulty::Easy, "EASY 6X6"),
                    (Difficulty::Normal, "NORMAL 9X9"),
                    (Difficulty::Hard, "HARD 9X9"),
                    (Difficulty::Endless, "ENDLESS 9X9"),
                ];
                let endless_unlocked = save.progress.is_endless_unlocked();

                for (idx, (diff, label)) in tiers.iter().enumerate() {
                    let in_prog = save.slot_in_progress(*diff);
                    let enabled = if continue_only {
                        in_prog
                    } else if *diff == Difficulty::Endless {
                        endless_unlocked
                    } else {
                        true
                    };
                    let rect = diff_btn_rect(idx);
                    set_menu_btn_with_badge(
                        app,
                        self,
                        idx,
                        rect,
                        enabled,
                        label,
                        *diff,
                        save,
                        continue_only,
                        palette,
                    );
                }

                set_menu_btn(
                    app,
                    self,
                    4,
                    MENU_BACK_RECT,
                    true,
                    false,
                    "BACK",
                    None,
                    palette,
                );
            }
            Screen::HowToPlay => {
                set_menu_header(
                    app,
                    self.title_text,
                    self.subtitle_text,
                    "HOW TO PLAY",
                    palette,
                );
                if let Some(entity) = app.entity(self.subtitle_text)
                    && let Ok(mut t) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
                {
                    t.text.push_str("ZERO CLUTTER, MANUAL CHECK SUDOKU");
                }

                set_shape_rect_styled(
                    app,
                    self.card_bg,
                    HOWTO_CARD_RECT,
                    18.0,
                    palette.card_fill,
                    palette.card_border,
                    4.0,
                );
                if let Some(entity) = app.entity(self.card_body_text) {
                    if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                        t.x = HOWTO_CARD_RECT.cx - HOWTO_CARD_RECT.w * 0.5 + 48.0;
                        t.y = HOWTO_CARD_RECT.cy - HOWTO_CARD_RECT.h * 0.5 + 96.0;
                    }
                    if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                        apply_font(&mut text.font, palette.font_ref);
                        text.size = 25.0;
                        text.align = TextAlign::Left;
                        text.max_width = Some(HOWTO_CARD_RECT.w - 96.0);
                        text.color = palette.btn_text;
                        text.text.clear();
                        text.text.push_str(
                            "1. FILL EVERY ROW, COLUMN AND BOX WITH UNIQUE DIGITS.\n\n\
                             2. TAP A CELL, THEN TAP A DIGIT ON THE NUMPAD.\n\n\
                             3. NO AUTO-ERRORS OR MISTAKE LIMITS - PLAY AT YOUR PACE.\n\n\
                             4. CHECK: FLASHES WRONG USER DIGITS WITHOUT SPOILING.\n\n\
                             5. NOTES / UNDO / ERASE: PENCIL MARKS AND FULL UNDO.\n\n\
                             6. PROGRESS AUTO-SAVES EVERY MOVE. CLEAR 300 PUZZLES TO UNLOCK ENDLESS.",
                        );
                    }
                }

                set_menu_btn(
                    app,
                    self,
                    0,
                    MENU_BACK_RECT,
                    true,
                    false,
                    "BACK",
                    None,
                    palette,
                );
            }
            Screen::Settings => {
                set_menu_header(
                    app,
                    self.title_text,
                    self.subtitle_text,
                    "SETTINGS",
                    palette,
                );
                if let Some(entity) = app.entity(self.subtitle_text)
                    && let Ok(mut t) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
                {
                    let _ = write!(t.text, "THEME: {}", save.settings.theme.name());
                }

                set_menu_btn(
                    app,
                    self,
                    0,
                    settings_btn_rect(0),
                    true,
                    save.settings.audio_enabled,
                    if save.settings.audio_enabled {
                        "AUDIO: ON"
                    } else {
                        "AUDIO: OFF"
                    },
                    None,
                    palette,
                );
                set_menu_btn(
                    app,
                    self,
                    1,
                    settings_btn_rect(1),
                    true,
                    save.settings.haptics_enabled,
                    if save.settings.haptics_enabled {
                        "HAPTICS: ON"
                    } else {
                        "HAPTICS: OFF"
                    },
                    None,
                    palette,
                );

                for i in 0..3 {
                    let chip_theme = ThemeId::from_u8(i as u8);
                    let active = save.settings.theme == chip_theme;
                    let rect = theme_chip_rect(i);
                    let (fill, border, txt_color) = if active {
                        (
                            palette.btn_active_fill,
                            palette.btn_active_border,
                            palette.btn_active_text,
                        )
                    } else {
                        (palette.btn_fill, palette.btn_border, palette.btn_text)
                    };
                    set_shape_rect_styled(app, self.theme_chips[i], rect, 14.0, fill, border, 4.0);
                    if let Some(entity) = app.entity(self.theme_chip_texts[i]) {
                        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity)
                        {
                            t.x = rect.cx;
                            t.y = palette.baseline_y_single(rect.cy, 28.0);
                        }
                        if let Ok(mut text) =
                            app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
                        {
                            apply_font(&mut text.font, palette.font_ref);
                            text.color = txt_color;
                            text.text.clear();
                            text.text.push_str(chip_theme.short_label());
                        }
                    }
                }

                set_menu_btn(
                    app,
                    self,
                    2,
                    settings_btn_rect(2),
                    true,
                    save.settings.pure_classic,
                    if save.settings.pure_classic {
                        "PURE CLASSIC: ON"
                    } else {
                        "PURE CLASSIC: OFF"
                    },
                    None,
                    palette,
                );
                set_menu_btn(
                    app,
                    self,
                    3,
                    settings_btn_rect(3),
                    true,
                    false,
                    "LEADERBOARD",
                    None,
                    palette,
                );
                set_menu_btn(
                    app,
                    self,
                    4,
                    settings_btn_rect(4),
                    true,
                    false,
                    "ACHIEVEMENTS",
                    None,
                    palette,
                );
                set_menu_btn(
                    app,
                    self,
                    5,
                    settings_btn_rect(5),
                    true,
                    false,
                    "WATCH AN AD",
                    None,
                    palette,
                );
                set_menu_btn(
                    app,
                    self,
                    6,
                    SETTINGS_BACK_RECT,
                    true,
                    false,
                    "BACK",
                    None,
                    palette,
                );

                let (info_fill, info_border, info_txt_color) = if state.pure_classic_info_open {
                    (
                        palette.btn_active_fill,
                        palette.btn_active_border,
                        palette.btn_active_text,
                    )
                } else {
                    (palette.btn_fill, palette.btn_border, palette.btn_text)
                };
                set_shape_rect_styled(
                    app,
                    self.pure_classic_info_btn,
                    PURE_CLASSIC_INFO_RECT,
                    16.0,
                    info_fill,
                    info_border,
                    4.0,
                );
                if let Some(entity) = app.entity(self.pure_classic_info_text) {
                    if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                        t.x = PURE_CLASSIC_INFO_RECT.cx;
                        t.y = palette.baseline_y_single(PURE_CLASSIC_INFO_RECT.cy, 36.0);
                    }
                    if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                        apply_font(&mut text.font, palette.font_ref);
                        text.color = info_txt_color;
                        text.text.clear();
                        text.text.push('?');
                    }
                }

                if state.pure_classic_info_open {
                    set_shape_visible(app, self.toast_bg, false);
                    set_text_alpha(app, self.toast_text, 0.0);
                    set_shape_rect_styled(
                        app,
                        self.pure_classic_popup_bg,
                        PURE_CLASSIC_POPUP_RECT,
                        14.0,
                        palette.card_fill,
                        palette.btn_active_border,
                        4.0,
                    );
                    if let Some(entity) = app.entity(self.pure_classic_popup_text) {
                        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity)
                        {
                            t.x = PURE_CLASSIC_POPUP_RECT.cx;
                            t.y = PURE_CLASSIC_POPUP_RECT.cy - 44.0;
                        }
                        if let Ok(mut text) =
                            app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
                        {
                            apply_font(&mut text.font, palette.font_ref);
                            text.color = palette.btn_text;
                            text.text.clear();
                            text.text.push_str(
                                "PURE CLASSIC MODE\nHides row, column, box, and same-number highlights for raw Nokia-style play.",
                            );
                        }
                    }
                } else {
                    sync_menu_toast(
                        app,
                        self.toast_bg,
                        self.toast_text,
                        state.toast_kind,
                        palette,
                    );
                }
            }
            Screen::Victory => {
                set_menu_header(
                    app,
                    self.title_text,
                    self.subtitle_text,
                    "PUZZLE CLEARED!",
                    palette,
                );
                let info = state.victory_info.unwrap_or_default();
                let diff_name = match info.difficulty {
                    Difficulty::Easy => "EASY 6X6",
                    Difficulty::Normal => "NORMAL 9X9",
                    Difficulty::Hard => "HARD 9X9",
                    Difficulty::Endless => "ENDLESS 9X9",
                };
                if let Some(entity) = app.entity(self.subtitle_text)
                    && let Ok(mut t) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
                {
                    let _ = write!(t.text, "{} #{}", diff_name, info.puzzle_index + 1);
                }

                set_shape_rect_styled(
                    app,
                    self.card_bg,
                    VICTORY_CARD_RECT,
                    18.0,
                    palette.card_fill,
                    palette.card_border,
                    4.0,
                );
                if let Some(entity) = app.entity(self.card_body_text) {
                    if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                        t.x = VICTORY_CARD_RECT.cx;
                        t.y = VICTORY_CARD_RECT.cy - 170.0;
                    }
                    if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                        apply_font(&mut text.font, palette.font_ref);
                        text.size = 32.0;
                        text.align = TextAlign::Center;
                        text.max_width = Some(VICTORY_CARD_RECT.w - 80.0);
                        text.color = palette.btn_text;
                        text.text.clear();
                        let mins = (info.elapsed_secs / 60).min(99);
                        let secs = info.elapsed_secs % 60;
                        let _ = writeln!(text.text, "CLEAR TIME: {mins:02}:{secs:02}");
                        let _ = writeln!(text.text, "CHECKS USED: {}", info.check_count);
                        let _ = writeln!(text.text, "CLEAN STREAK: {}", info.streak);
                        if info.difficulty == Difficulty::Endless {
                            let _ = writeln!(
                                text.text,
                                "ENDLESS CLEARED: {}",
                                save.progress.endless_cleared
                            );
                        }
                        if let Some(milestone) = info.milestone_unlocked {
                            if info.difficulty == Difficulty::Endless {
                                let _ =
                                    writeln!(text.text, "ENDLESS MILESTONE: {milestone} CLEARED!");
                            } else {
                                let _ = writeln!(text.text, "MILESTONE: {milestone}/100 CLEARED!");
                            }
                        }
                        if info.difficulty_completed {
                            let _ = writeln!(text.text, "TIER COMPLETE: 100/100!");
                        }
                        if info.endless_just_unlocked {
                            let _ = write!(text.text, "ENDLESS MODE UNLOCKED!");
                        }
                    }
                }

                set_menu_btn(
                    app,
                    self,
                    0,
                    VICTORY_NEXT_RECT,
                    true,
                    true,
                    "NEXT PUZZLE",
                    None,
                    palette,
                );
                set_menu_btn(
                    app,
                    self,
                    1,
                    VICTORY_MENU_RECT,
                    true,
                    false,
                    "MAIN MENU",
                    None,
                    palette,
                );
            }
            Screen::Gameplay => {}
        }
    }
}

fn set_menu_header(
    app: &mut GameApp,
    title_id: StableId,
    sub_id: StableId,
    title: &str,
    palette: &ThemePalette,
) {
    if let Some(entity) = app.entity(title_id) {
        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
            t.x = 540.0;
            t.y = palette.baseline_y_single(310.0, 56.0);
        }
        if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
            apply_font(&mut text.font, palette.font_ref);
            text.color = palette.title_text;
            text.text.clear();
            text.text.push_str(title);
        }
    }
    if let Some(entity) = app.entity(sub_id) {
        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
            t.x = 540.0;
            t.y = palette.baseline_y_single(402.0, 26.0);
        }
        if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
            apply_font(&mut text.font, palette.font_ref);
            text.color = palette.subtitle_text;
            text.text.clear();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn set_menu_btn(
    app: &mut GameApp,
    menu: &MenuViewEntities,
    slot: usize,
    rect: Rect,
    enabled: bool,
    active: bool,
    label: &str,
    badge: Option<&str>,
    palette: &ThemePalette,
) {
    let (fill, border, txt_color) = if !enabled {
        (
            palette.btn_disabled_fill,
            palette.btn_disabled_border,
            palette.btn_disabled_text,
        )
    } else if active {
        (
            palette.btn_active_fill,
            palette.btn_active_border,
            palette.btn_active_text,
        )
    } else {
        (palette.btn_fill, palette.btn_border, palette.btn_text)
    };

    set_shape_rect_styled(app, menu.buttons[slot], rect, 16.0, fill, border, 4.0);
    if let Some(entity) = app.entity(menu.btn_labels[slot]) {
        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
            t.x = if badge.is_some() {
                rect.cx - rect.w * 0.5 + 38.0
            } else {
                rect.cx
            };
            t.y = palette.baseline_y_single(rect.cy, 34.0);
        }
        if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
            apply_font(&mut text.font, palette.font_ref);
            text.align = if badge.is_some() {
                TextAlign::Left
            } else {
                TextAlign::Center
            };
            text.color = txt_color;
            text.text.clear();
            text.text.push_str(label);
        }
    }
    if let Some(b) = badge {
        if let Some(entity) = app.entity(menu.btn_badges[slot]) {
            if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
                t.x = rect.cx + rect.w * 0.5 - 38.0;
                t.y = palette.baseline_y_single(rect.cy, 24.0);
            }
            if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
                apply_font(&mut text.font, palette.font_ref);
                text.color = if enabled {
                    palette.subtitle_text
                } else {
                    palette.btn_disabled_text
                };
                text.text.clear();
                text.text.push_str(b);
            }
        }
    } else {
        set_text_alpha(app, menu.btn_badges[slot], 0.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn set_menu_btn_with_badge(
    app: &mut GameApp,
    menu: &MenuViewEntities,
    slot: usize,
    rect: Rect,
    enabled: bool,
    label: &str,
    diff: Difficulty,
    save: &SaveData,
    continue_only: bool,
    palette: &ThemePalette,
) {
    set_menu_btn(
        app,
        menu,
        slot,
        rect,
        enabled,
        false,
        label,
        Some(""),
        palette,
    );
    if let Some(entity) = app.entity(menu.btn_badges[slot])
        && let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
    {
        text.text.clear();
        if diff == Difficulty::Endless {
            if continue_only {
                if save.slot_in_progress(diff) {
                    let slot_data = &save.active_slots[diff.slot_index()];
                    let _ = write!(text.text, "#{} IN PROGRESS", slot_data.puzzle_index + 1);
                } else if save.progress.is_endless_unlocked() {
                    text.text.push_str("NO SAVE");
                } else {
                    let _ = write!(
                        text.text,
                        "LOCKED {}/{}",
                        save.progress.total_fixed_cleared(),
                        PUZZLES_PER_DIFFICULTY * 3
                    );
                }
            } else if save.progress.is_endless_unlocked() {
                let _ = write!(text.text, "{} CLEARED", save.progress.endless_cleared);
            } else {
                let _ = write!(
                    text.text,
                    "LOCKED {}/{}",
                    save.progress.total_fixed_cleared(),
                    PUZZLES_PER_DIFFICULTY * 3
                );
            }
        } else if continue_only {
            if save.slot_in_progress(diff) {
                let slot_data = &save.active_slots[diff.slot_index()];
                let _ = write!(text.text, "#{} IN PROGRESS", slot_data.puzzle_index + 1);
            } else {
                text.text.push_str("NO SAVE");
            }
        } else {
            let _ = write!(
                text.text,
                "{}/{}",
                save.progress.cleared_count(diff),
                PUZZLES_PER_DIFFICULTY
            );
        }
    }
}

fn sync_menu_toast(
    app: &mut GameApp,
    bg_id: StableId,
    text_id: StableId,
    kind: ToastKind,
    palette: &ThemePalette,
) {
    let msg = match kind {
        ToastKind::ComingSoon(msg) | ToastKind::Info(msg) => msg,
        _ => {
            set_shape_visible(app, bg_id, false);
            set_text_alpha(app, text_id, 0.0);
            return;
        }
    };
    set_shape_rect_styled(
        app,
        bg_id,
        MENU_TOAST_RECT,
        12.0,
        palette.toast_info_fill,
        palette.toast_info_border,
        3.0,
    );
    if let Some(entity) = app.entity(text_id) {
        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
            t.x = MENU_TOAST_RECT.cx;
            t.y = palette.baseline_y_single(MENU_TOAST_RECT.cy, 24.0);
        }
        if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
            apply_font(&mut text.font, palette.font_ref);
            text.color = palette.btn_text;
            text.text.clear();
            text.text.push_str(msg);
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
    color: [f32; 4],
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
            color,
        );
        used += 1;
        c += box_cols;
    }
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
            color,
        );
        used += 1;
        r += box_rows;
    }
    for &id in &dividers[used..] {
        set_shape_visible(app, id, false);
    }
}

fn set_divider(app: &mut GameApp, id: StableId, cx: f32, cy: f32, w: f32, h: f32, color: [f32; 4]) {
    if let Some(entity) = app.entity(id) {
        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
            t.x = cx;
            t.y = cy;
            t.scale_x = 1.0;
            t.scale_y = 1.0;
        }
        if let Ok(mut s) = app.world_mut().world_mut().get::<&mut ShapeSdf>(entity) {
            s.size = [w, h];
            s.fill = color;
            s.border = color;
        }
    }
}

fn sync_toast(
    app: &mut GameApp,
    bg_id: StableId,
    text_id: StableId,
    kind: ToastKind,
    palette: &ThemePalette,
) {
    if kind == ToastKind::None {
        set_shape_visible(app, bg_id, false);
        set_text_alpha(app, text_id, 0.0);
        return;
    }
    let (fill, border) = match kind {
        ToastKind::Errors(_) => (palette.toast_err_fill, palette.toast_err_border),
        _ => (palette.toast_info_fill, palette.toast_info_border),
    };
    set_shape_style(app, bg_id, true, fill, border);
    if let Some(entity) = app.entity(text_id) {
        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
            t.y = palette.baseline_y_single(TOAST_RECT.cy, 26.0);
        }
        if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
            apply_font(&mut text.font, palette.font_ref);
            text.color = match kind {
                ToastKind::Errors(_) => palette.error_text,
                _ => palette.btn_text,
            };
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
                        Difficulty::Easy => "EASY 6X6",
                        Difficulty::Normal => "NORMAL 9X9",
                        Difficulty::Hard => "HARD 9X9",
                        Difficulty::Endless => "ENDLESS 9X9",
                    };
                    text.text.push_str(label);
                }
                ToastKind::ComingSoon(msg) | ToastKind::Info(msg) => {
                    text.text.push_str(msg);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_button_text(
    app: &mut GameApp,
    btn_id: StableId,
    text_id: StableId,
    rect: Rect,
    size_px: f32,
    fill: [f32; 4],
    border: [f32; 4],
    txt_color: [f32; 4],
    label: &str,
    palette: &ThemePalette,
) {
    set_shape_style(app, btn_id, true, fill, border);
    if let Some(entity) = app.entity(text_id) {
        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
            t.y = palette.baseline_y_single(rect.cy, size_px);
        }
        if let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity) {
            apply_font(&mut text.font, palette.font_ref);
            text.color = txt_color;
            text.text.clear();
            text.text.push_str(label);
        }
    }
}

fn set_shape_rect_styled(
    app: &mut GameApp,
    id: StableId,
    rect: Rect,
    corner_radius: f32,
    fill: [f32; 4],
    border: [f32; 4],
    border_width: f32,
) {
    if let Some(entity) = app.entity(id) {
        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
            t.x = rect.cx;
            t.y = rect.cy;
            t.scale_x = 1.0;
            t.scale_y = 1.0;
        }
        if let Ok(mut s) = app.world_mut().world_mut().get::<&mut ShapeSdf>(entity) {
            s.size = [rect.w, rect.h];
            s.corner_radius = corner_radius;
            s.fill = fill;
            s.border = border;
            s.border_width = border_width;
        }
    }
}

fn set_shape_style(
    app: &mut GameApp,
    id: StableId,
    visible: bool,
    fill: [f32; 4],
    border: [f32; 4],
) {
    let scale = if visible { 1.0 } else { 0.0 };
    if let Some(entity) = app.entity(id) {
        if let Ok(mut t) = app.world_mut().world_mut().get::<&mut Transform>(entity) {
            t.scale_x = scale;
            t.scale_y = scale;
        }
        if let Ok(mut s) = app.world_mut().world_mut().get::<&mut ShapeSdf>(entity) {
            s.fill = fill;
            s.border = border;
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

fn set_text_alpha(app: &mut GameApp, id: StableId, alpha: f32) {
    if let Some(entity) = app.entity(id)
        && let Ok(mut text) = app.world_mut().world_mut().get::<&mut TextMsdf>(entity)
    {
        text.color[3] = alpha;
    }
}

fn apply_font(dst: &mut String, font_ref: &str) {
    if dst != font_ref {
        dst.clear();
        dst.push_str(font_ref);
    }
}

fn reserve_string(s: &mut String, target: usize) {
    let extra = target.saturating_sub(s.capacity());
    if extra > 0 {
        s.reserve(extra);
    }
}
