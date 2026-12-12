//! Game logic: components, fixed systems, state persistence, and plugin registration.
//!
//! This crate is an `rlib` so both the Android `cdylib` and the host
//! binary link the same code without disabling Fat LTO.

pub mod audio;
pub mod game;
pub mod services;
pub mod state;
pub mod ui;

use mp_runtime::prelude::*;

pub use audio::{HapticCue, SfxCue, build_clip_bank, haptic_primitive_for_cue};
pub use services::ServiceCommand;
pub use state::{SAVE_KEY, SAVE_MAX_BYTES};
pub use ui::{
    apply_loaded_save, on_ad_reply, on_auth_reply, on_back_press, on_consent_reply, on_focus_lost,
    on_services_startup, take_pending_haptics, take_pending_save, take_pending_services,
};

#[derive(Default)]
pub struct SudokuLegacy;

impl GamePlugin for SudokuLegacy {
    fn register(&self, app: &mut GameApp) {
        app.register_component::<ui::GameplaySnapshot>("SudokuGameplaySnapshot");
        app.add_fixed_system(FixedStage::PreUpdate, ui::initialize_gameplay);
        app.add_fixed_system(FixedStage::Update, ui::process_gameplay_input);
        app.add_fixed_system(FixedStage::Update, ui::tick_gameplay_timers);
        app.add_fixed_system(FixedStage::PostUpdate, ui::sync_gameplay_render);
        app.add_fixed_system(FixedStage::PostUpdate, ui::flush_gameplay_audio);
    }

    fn audio_bank(&self) -> Option<Arc<ClipBank>> {
        Some(audio::build_clip_bank())
    }
}
