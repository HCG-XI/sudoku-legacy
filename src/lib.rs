//! Android entry points. Game logic lives in the `sudoku-legacy-core` crate.
//!
//! `mp_player_host::PlayerHost` provides presentation; register custom
//! systems and components in [`SudokuLegacy`].

pub use sudoku_legacy_core::SudokuLegacy;

#[cfg(target_os = "android")]
// SAFETY: GameActivity looks up the unmangled `android_main` symbol.
#[unsafe(no_mangle)]
fn android_main(app: mp_android::AndroidApp) {
    mp_android::init_logging();
    let game = mp_player_host::PlayerHost::new(&app);
    mp_android::run(app, game);
}

#[cfg(target_os = "android")]
// SAFETY: `android_on_create` is resolved with `dlsym` from the cdylib.
#[unsafe(no_mangle)]
pub fn android_on_create(state: &mp_android::OnCreateState) {
    mp_android::init_logging();
    mp_android::on_create(state);
}
