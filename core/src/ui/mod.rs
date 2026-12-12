//! 2D UI layout, grid rendering, and touch screen controllers.

pub mod grid_view;
pub mod screens;

#[cfg(test)]
mod tests;

pub use grid_view::{
    BACK_RECT, CANVAS_HEIGHT, CANVAS_WIDTH, CHECK_RECT, ERASE_RECT, GRID_LEFT, GRID_SIDE, GRID_TOP,
    GridViewEntities, GridViewState, NOTES_RECT, PAUSE_RECT, Rect, TIMER_RECT, ToastKind,
    UNDO_RECT, cell_rect, numpad_rect,
};
pub use screens::{
    ERROR_FLASH_TICKS, GameplaySnapshot, GameplayState, TOAST_TICKS, UiAction, hit_test,
    initialize_gameplay, process_gameplay_input, sync_gameplay_render, tick_gameplay_timers,
};
