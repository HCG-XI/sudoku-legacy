use sudoku_legacy_core::SudokuLegacy;

fn main() -> std::process::ExitCode {
    mp_runner::host::run::<SudokuLegacy>()
}
