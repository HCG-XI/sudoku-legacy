//! 2D UI layout, themes, grid/menu rendering, and touch screen controllers.

pub mod grid_view;
pub mod screens;
pub mod theme;

#[cfg(test)]
mod tests;

pub use grid_view::{
    AllViewEntities, AppViewState, BACK_RECT, CANVAS_HEIGHT, CANVAS_WIDTH, CHECK_RECT, ERASE_RECT,
    GRID_LEFT, GRID_SIDE, GRID_TOP, GridViewEntities, HOWTO_CARD_RECT, MENU_BACK_RECT,
    MENU_TOAST_RECT, MenuViewEntities, NOTES_RECT, PAUSE_MENU_RECT, PAUSE_RECT, PAUSE_RESUME_RECT,
    PURE_CLASSIC_INFO_RECT, PURE_CLASSIC_POPUP_RECT, Rect, SETTINGS_BACK_RECT, TIMER_RECT,
    ToastKind, UNDO_RECT, VICTORY_CARD_RECT, VICTORY_MENU_RECT, VICTORY_NEXT_RECT, cell_rect,
    diff_btn_rect, main_menu_btn_rect, numpad_rect, settings_btn_rect, theme_chip_rect,
};
pub use screens::{
    ERROR_FLASH_TICKS, GameplaySnapshot, GameplayState, TOAST_TICKS, UiAction, apply_loaded_save,
    flush_gameplay_audio, hit_test, hit_test_screen, initialize_gameplay, on_ad_reply,
    on_auth_reply, on_back_press, on_consent_reply, on_focus_lost, on_services_startup,
    process_gameplay_input, sync_gameplay_render, take_pending_haptics, take_pending_save,
    take_pending_services, tick_gameplay_timers,
};
pub use theme::{
    CLASSIC_PAPER, DARK_MINIMAL, MODERN_FONT_REF, PIXEL_FONT_REF, RETRO_NOKIA, ThemeId,
    ThemePalette,
};
