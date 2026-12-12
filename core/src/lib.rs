//! Game logic: components, fixed systems and plugin registration.
//!
//! This crate is an `rlib` so both the Android `cdylib` and the host
//! binary link the same code without disabling Fat LTO.

pub mod game;

use mp_runtime::prelude::*;

#[derive(Default)]
pub struct SudokuLegacy;

impl GamePlugin for SudokuLegacy {
    fn register(&self, _app: &mut GameApp) {
        // Register custom components and FixedStage systems here.
    }
}
