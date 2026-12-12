//! Visual themes (`Retro Nokia`, `Dark Minimal`, `Classic Paper`) and font metrics.

/// Retro Nokia pixel font baked from `Silkscreen-Regular.ttf`.
pub const PIXEL_FONT_REF: &str = "../assets/fonts/silkscreen.msdf.json";

/// Clean modern sans-serif font baked from `LiberationSans-Bold.ttf`.
pub const MODERN_FONT_REF: &str = "../assets/fonts/sans.msdf.json";

/// Supported visual themes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ThemeId {
    #[default]
    RetroNokia = 0,
    DarkMinimal = 1,
    ClassicPaper = 2,
}

impl ThemeId {
    /// Decodes a persisted theme byte, falling back to [`ThemeId::RetroNokia`].
    pub const fn from_u8(raw: u8) -> Self {
        match raw {
            1 => Self::DarkMinimal,
            2 => Self::ClassicPaper,
            _ => Self::RetroNokia,
        }
    }

    /// Cycles to the next theme.
    pub const fn next(self) -> Self {
        match self {
            Self::RetroNokia => Self::DarkMinimal,
            Self::DarkMinimal => Self::ClassicPaper,
            Self::ClassicPaper => Self::RetroNokia,
        }
    }

    /// Short uppercase label for Settings chips.
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::RetroNokia => "NOKIA",
            Self::DarkMinimal => "DARK",
            Self::ClassicPaper => "PAPER",
        }
    }

    /// Descriptive label.
    pub const fn name(self) -> &'static str {
        match self {
            Self::RetroNokia => "RETRO NOKIA",
            Self::DarkMinimal => "DARK MINIMAL",
            Self::ClassicPaper => "CLASSIC PAPER",
        }
    }
}

/// Complete sRGB palette and MSDF font metrics for one theme.
#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub font_ref: &'static str,
    pub baseline_factor: f32,
    pub line_height_factor: f32,

    pub background: [f32; 4],
    pub frame_fill: [f32; 4],
    pub frame_border: [f32; 4],
    pub divider: [f32; 4],

    pub given_fill: [f32; 4],
    pub user_fill: [f32; 4],
    pub peer_fill: [f32; 4],
    pub cell_border: [f32; 4],

    pub selected_fill: [f32; 4],
    pub selected_border: [f32; 4],

    pub error_fill: [f32; 4],
    pub error_border: [f32; 4],

    pub given_text: [f32; 4],
    pub user_text: [f32; 4],
    pub selected_text: [f32; 4],
    pub error_text: [f32; 4],
    pub note_text: [f32; 4],
    pub selected_note_text: [f32; 4],

    pub btn_fill: [f32; 4],
    pub btn_border: [f32; 4],
    pub btn_text: [f32; 4],

    pub btn_disabled_fill: [f32; 4],
    pub btn_disabled_border: [f32; 4],
    pub btn_disabled_text: [f32; 4],

    pub btn_active_fill: [f32; 4],
    pub btn_active_border: [f32; 4],
    pub btn_active_text: [f32; 4],

    pub timer_fill: [f32; 4],
    pub timer_border: [f32; 4],

    pub toast_info_fill: [f32; 4],
    pub toast_info_border: [f32; 4],
    pub toast_err_fill: [f32; 4],
    pub toast_err_border: [f32; 4],

    pub pause_fill: [f32; 4],
    pub card_fill: [f32; 4],
    pub card_border: [f32; 4],
    pub title_text: [f32; 4],
    pub subtitle_text: [f32; 4],
}

impl ThemePalette {
    /// Returns the static palette for `theme`.
    pub const fn for_theme(theme: ThemeId) -> &'static Self {
        match theme {
            ThemeId::RetroNokia => &RETRO_NOKIA,
            ThemeId::DarkMinimal => &DARK_MINIMAL,
            ThemeId::ClassicPaper => &CLASSIC_PAPER,
        }
    }

    /// Baseline Y for single-line text centered at `cy`.
    #[inline]
    pub fn baseline_y_single(&self, cy: f32, size_px: f32) -> f32 {
        cy + self.baseline_factor * size_px
    }

    /// Baseline Y for `line_count`-line text centered at `cy`.
    #[inline]
    pub fn baseline_y_multiline(&self, cy: f32, size_px: f32, line_count: usize) -> f32 {
        let lines = line_count.max(1) as f32;
        cy + (self.baseline_factor - (lines - 1.0) * 0.5 * self.line_height_factor) * size_px
    }
}

pub const RETRO_NOKIA: ThemePalette = ThemePalette {
    font_ref: PIXEL_FONT_REF,
    baseline_factor: 0.3125,
    line_height_factor: 1.28,

    background: [0.11, 0.23, 0.14, 1.0],
    frame_fill: [0.06, 0.14, 0.08, 1.0],
    frame_border: [0.88, 0.98, 0.85, 1.0],
    divider: [0.88, 0.98, 0.85, 1.0],

    given_fill: [0.075, 0.18, 0.105, 1.0],
    user_fill: [0.145, 0.295, 0.185, 1.0],
    peer_fill: [0.195, 0.365, 0.24, 1.0],
    cell_border: [0.35, 0.55, 0.39, 1.0],

    selected_fill: [0.82, 0.96, 0.74, 1.0],
    selected_border: [0.04, 0.10, 0.05, 1.0],

    error_fill: [0.68, 0.16, 0.14, 1.0],
    error_border: [1.0, 0.56, 0.38, 1.0],

    given_text: [0.95, 1.0, 0.92, 1.0],
    user_text: [0.76, 0.99, 0.48, 1.0],
    selected_text: [0.04, 0.10, 0.05, 1.0],
    error_text: [1.0, 0.96, 0.92, 1.0],
    note_text: [0.74, 0.91, 0.72, 1.0],
    selected_note_text: [0.08, 0.18, 0.10, 1.0],

    btn_fill: [0.15, 0.31, 0.19, 1.0],
    btn_border: [0.78, 0.94, 0.76, 1.0],
    btn_text: [0.92, 0.99, 0.89, 1.0],

    btn_disabled_fill: [0.09, 0.18, 0.11, 1.0],
    btn_disabled_border: [0.30, 0.44, 0.33, 1.0],
    btn_disabled_text: [0.46, 0.62, 0.48, 1.0],

    btn_active_fill: [0.82, 0.96, 0.74, 1.0],
    btn_active_border: [0.06, 0.15, 0.08, 1.0],
    btn_active_text: [0.05, 0.12, 0.06, 1.0],

    timer_fill: [0.08, 0.19, 0.11, 1.0],
    timer_border: [0.42, 0.64, 0.46, 1.0],

    toast_info_fill: [0.18, 0.42, 0.25, 1.0],
    toast_info_border: [0.80, 0.97, 0.75, 1.0],
    toast_err_fill: [0.58, 0.15, 0.13, 1.0],
    toast_err_border: [1.0, 0.56, 0.38, 1.0],

    pause_fill: [0.08, 0.18, 0.10, 0.97],
    card_fill: [0.08, 0.19, 0.11, 1.0],
    card_border: [0.72, 0.92, 0.70, 1.0],
    title_text: [0.92, 0.99, 0.89, 1.0],
    subtitle_text: [0.74, 0.96, 0.60, 1.0],
};

pub const DARK_MINIMAL: ThemePalette = ThemePalette {
    font_ref: MODERN_FONT_REF,
    baseline_factor: 0.3338,
    line_height_factor: 1.15,

    background: [0.045, 0.05, 0.065, 1.0],
    frame_fill: [0.08, 0.09, 0.115, 1.0],
    frame_border: [0.42, 0.50, 0.64, 1.0],
    divider: [0.55, 0.65, 0.80, 1.0],

    given_fill: [0.085, 0.095, 0.125, 1.0],
    user_fill: [0.12, 0.135, 0.175, 1.0],
    peer_fill: [0.17, 0.20, 0.27, 1.0],
    cell_border: [0.24, 0.28, 0.36, 1.0],

    selected_fill: [0.22, 0.50, 0.84, 1.0],
    selected_border: [0.68, 0.88, 1.0, 1.0],

    error_fill: [0.64, 0.16, 0.20, 1.0],
    error_border: [1.0, 0.52, 0.52, 1.0],

    given_text: [0.95, 0.97, 1.0, 1.0],
    user_text: [0.42, 0.85, 1.0, 1.0],
    selected_text: [1.0, 1.0, 1.0, 1.0],
    error_text: [1.0, 0.95, 0.95, 1.0],
    note_text: [0.66, 0.74, 0.86, 1.0],
    selected_note_text: [0.94, 0.97, 1.0, 1.0],

    btn_fill: [0.12, 0.14, 0.19, 1.0],
    btn_border: [0.38, 0.48, 0.64, 1.0],
    btn_text: [0.93, 0.96, 1.0, 1.0],

    btn_disabled_fill: [0.075, 0.085, 0.11, 1.0],
    btn_disabled_border: [0.20, 0.23, 0.30, 1.0],
    btn_disabled_text: [0.42, 0.46, 0.56, 1.0],

    btn_active_fill: [0.35, 0.74, 0.96, 1.0],
    btn_active_border: [0.82, 0.95, 1.0, 1.0],
    btn_active_text: [0.04, 0.06, 0.09, 1.0],

    timer_fill: [0.08, 0.095, 0.13, 1.0],
    timer_border: [0.30, 0.36, 0.48, 1.0],

    toast_info_fill: [0.16, 0.36, 0.56, 1.0],
    toast_info_border: [0.48, 0.82, 1.0, 1.0],
    toast_err_fill: [0.58, 0.15, 0.19, 1.0],
    toast_err_border: [1.0, 0.52, 0.52, 1.0],

    pause_fill: [0.05, 0.06, 0.08, 0.97],
    card_fill: [0.09, 0.105, 0.14, 1.0],
    card_border: [0.36, 0.46, 0.62, 1.0],
    title_text: [0.95, 0.97, 1.0, 1.0],
    subtitle_text: [0.45, 0.84, 1.0, 1.0],
};

pub const CLASSIC_PAPER: ThemePalette = ThemePalette {
    font_ref: MODERN_FONT_REF,
    baseline_factor: 0.3338,
    line_height_factor: 1.15,

    background: [0.945, 0.925, 0.875, 1.0],
    frame_fill: [0.85, 0.82, 0.76, 1.0],
    frame_border: [0.14, 0.13, 0.12, 1.0],
    divider: [0.14, 0.13, 0.12, 1.0],

    given_fill: [0.89, 0.865, 0.81, 1.0],
    user_fill: [0.985, 0.975, 0.945, 1.0],
    peer_fill: [0.92, 0.90, 0.82, 1.0],
    cell_border: [0.64, 0.60, 0.54, 1.0],

    selected_fill: [0.96, 0.84, 0.46, 1.0],
    selected_border: [0.16, 0.14, 0.12, 1.0],

    error_fill: [0.86, 0.24, 0.22, 1.0],
    error_border: [0.52, 0.08, 0.08, 1.0],

    given_text: [0.11, 0.10, 0.09, 1.0],
    user_text: [0.11, 0.31, 0.70, 1.0],
    selected_text: [0.10, 0.09, 0.08, 1.0],
    error_text: [1.0, 0.98, 0.96, 1.0],
    note_text: [0.34, 0.33, 0.31, 1.0],
    selected_note_text: [0.14, 0.12, 0.10, 1.0],

    btn_fill: [0.98, 0.965, 0.93, 1.0],
    btn_border: [0.22, 0.20, 0.18, 1.0],
    btn_text: [0.12, 0.11, 0.10, 1.0],

    btn_disabled_fill: [0.88, 0.86, 0.81, 1.0],
    btn_disabled_border: [0.68, 0.65, 0.60, 1.0],
    btn_disabled_text: [0.54, 0.51, 0.47, 1.0],

    btn_active_fill: [0.18, 0.36, 0.68, 1.0],
    btn_active_border: [0.09, 0.20, 0.42, 1.0],
    btn_active_text: [0.99, 0.98, 0.96, 1.0],

    timer_fill: [0.90, 0.875, 0.82, 1.0],
    timer_border: [0.42, 0.39, 0.35, 1.0],

    toast_info_fill: [0.19, 0.46, 0.32, 1.0],
    toast_info_border: [0.10, 0.28, 0.18, 1.0],
    toast_err_fill: [0.78, 0.20, 0.18, 1.0],
    toast_err_border: [0.45, 0.08, 0.08, 1.0],

    pause_fill: [0.94, 0.92, 0.87, 0.97],
    card_fill: [0.98, 0.97, 0.94, 1.0],
    card_border: [0.24, 0.22, 0.20, 1.0],
    title_text: [0.11, 0.10, 0.09, 1.0],
    subtitle_text: [0.14, 0.34, 0.68, 1.0],
};
