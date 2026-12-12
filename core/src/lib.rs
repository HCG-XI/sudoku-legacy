//! Game logic: components, fixed systems and plugin registration.
//!
//! This crate is an `rlib` so both the Android `cdylib` and the host
//! binary link the same code without disabling Fat LTO.

pub mod game;
pub mod ui;

use mp_runtime::prelude::*;

#[derive(Default)]
pub struct SudokuLegacy;

impl GamePlugin for SudokuLegacy {
    fn register(&self, app: &mut GameApp) {
        app.register_component::<ui::GameplaySnapshot>("SudokuGameplaySnapshot");
        app.add_fixed_system(FixedStage::PreUpdate, ui::initialize_gameplay);
        app.add_fixed_system(FixedStage::Update, ui::process_gameplay_input);
        app.add_fixed_system(FixedStage::Update, ui::tick_gameplay_timers);
        app.add_fixed_system(FixedStage::PostUpdate, ui::sync_gameplay_render);
    }
}
