# SPEC.md — Sudoku Legacy (v1.0)

## 1. Scope & Target
- **Title (Working):** Sudoku Legacy
- **Platform:** Android-only (`v1.0`, Portrait Mode); iOS deferred.
- **Engine:** MindPalace (Rust 2D Android-first engine) — `https://github.com/AhmedAlDiab/MindPalace-The-Open-Game-Engine`.
- **Connectivity:** 100% playable offline; optional Google Play Games v2 sign-in for Achievements & Leaderboards.
- **Core Pillars:** Zero visual clutter, manual verification without auto-error punishment, Nokia retro nostalgia + modern touch ergonomics.

## 2. Core Loop & Game Modes
- **Core Loop:** Main Menu (`Play a New Game` / `Continue`) -> Difficulty Select -> Grid Input & Manual `Check` -> Win -> Update Stats/Achievements/Leaderboards -> 1 Post-Puzzle Break Ad -> Next Puzzle.
- **Easy (6x6):** 100 fixed unique-solution puzzles; 2x3 sub-boxes; digits `1–6`; unlocked by default.
- **Normal (9x9):** 100 fixed unique-solution puzzles; 3x3 sub-boxes; digits `1–9`; unlocked by default.
- **Hard (9x9):** 100 fixed unique-solution puzzles; 3x3 sub-boxes; digits `1–9`; fewer givens; unlocked by default.
- **Endless (9x9):** Infinite deterministic puzzles harder than Hard; 3x3 sub-boxes; digits `1–9`; **locked until all 300 puzzles (Easy + Normal + Hard) are cleared**.

## 3. Core Mechanics
- **Manual Check System:**
  - No real-time auto-error checking, no mistake limit, no Game Over.
  - Pressing `Check` validates user-entered cells only against the unique solution:
    - **Errors present:** Flash/highlight wrong cells temporarily without revealing the correct digit.
    - **No errors (incomplete):** Quiet confirmation toast/message.
    - **No errors (complete):** Trigger Victory Overlay immediately.
  - Track `check_count` per puzzle for clean-solve streak achievements.
- **Input & Controls:**
  - Tap cell -> tap digit on bottom numpad (`1–6` for Easy, `1–9` for 9x9).
  - Given cells are immutable.
  - Tools: `Undo` (step back), `Erase` (clear selected user cell), `Notes` (toggle mini-grid pencil marks inside a cell).
- **Timer & Auto-Save:**
  - `MM:SS` timer starts on puzzle load; pauses on Pause menu or Android `LostFocus` (hide grid while paused).
  - Instant auto-save on every move, Pause, and Android `LostFocus`; independent save slot per difficulty mode.

## 4. Screen Flow & UI
- **Main Menu (4 buttons):**
  - `Continue`: Disabled on first launch until any game is started; opens Difficulty Select with only in-progress modes enabled.
  - `Play a New Game`: Opens Difficulty Select (`Easy`, `Normal`, `Hard`, locked `Endless`).
  - `How to Play`: Concise rules and button guide (`Check`, `Notes`, `Undo`, `Erase`).
  - `Settings`: Audio/Haptics toggles, Theme selector icons, Pure Classic Mode toggle (disables modern row/col/same-digit highlights), `Leaderboard` (Play Games), `Achievements` (Play Games), `Watch an Ad` (optional dev support).
- **Gameplay Screen (Vertical / One-Handed):**
  - **Header:** `Sudoku # X/100` (or `Endless # X`), difficulty label, Pause icon.
  - **Grid:** Full-width with clear thick sub-box dividers (2x3 or 3x3).
  - **Action Bar (below grid):** `Check` (left), `MM:SS` Timer (center), `Back` (right).
  - **Bottom Controls:** Mini toolbar (`Undo`, `Erase`, `Notes`) above touch numpad (`1–6` or `1–9`).
- **Victory Overlay:** Puzzle ID, difficulty, clear time, `check_count`, Achievement Unlocked notice (if any), `Next Puzzle`, `Menu`.

## 5. Visual Themes, Cell States, Audio & Haptics
- **Themes:**
  - `Retro Nokia` (Default): Classic dark/mid green background, crisp white/light grid lines, pixel font, inverted black/green selection.
  - `Dark Minimal`: AMOLED-friendly charcoal background, clean modern MSDF font, muted accents.
  - `Classic Paper`: Off-white paper background, dark ink digits.
- **5 Distinct Cell States:** Given (bold + subtle tint), User Input (distinct weight/color), Selected (high-contrast frame/inversion), Wrong on Check (temporary warning flash/frame), Notes (mini sub-grid digits).
- **Audio & Haptics:** Subtle retro beep (Nokia theme) or soft click (modern themes) on input, short win jingle, full Mute toggle; light haptic tap on input, double-pulse haptic on Check error.

## 6. Services & Monetization
- **Google Play Games v2 (`22.1.0`):**
  - Sign-in for cloud Achievements & Leaderboards.
  - **Achievements (per difficulty):** Every 10 levels cleared (`10, 20, ..., 100`), 5 consecutive error-free solves (streak), 100/100 difficulty completion, Endless unlock, Endless clear milestones.
  - **Leaderboards:** Total puzzles cleared, fastest clear times, highest Endless streak.
- **AdMob (`25.5.0`):**
  - Exactly **1 Interstitial Ad** after puzzle completion (Break Time).
  - Optional Rewarded/Interstitial Ad via Settings -> `Watch an Ad`.
  - Zero other ad formats.

## 7. MindPalace Technical Constraints
- **2D-Only Build:** Use `mp_render_2d` + 2D MSDF HUD only; exclude `mp_render_3d` (`0 KB` 3D overhead).
- **Packaging & Compliance:** 16 KB ELF page-size alignment (`4/4` `LOAD` at `0x4000`, `zipalign -c -P 16 4`).
- **Compile-Out SDKs:** Enable only AdMob and Play Games v2 in `mindpalace.toml`; compile out unused SDKs (Play Billing, LevelPlay).
- **Zero-Allocation Hot Loops:** 0 heap allocations in simulation tick, quad batching, touch ingestion, HUD layout, and audio callback.
- **Determinism:** Use MindPalace `Xoshiro256++` RNG and canonical `state_hash` for Endless seed generation and leaderboard score verification.
- **Android Lifecycle:** Hook `LostFocus` / `AudioFocus` to auto-pause timer, hide grid, flush auto-save, and pause/resume audio safely.

## 8. Strict Anti-Features (FORBIDDEN)
- NO lives, hearts, or 3-mistakes Game Over.
- NO banner ads or mid-puzzle interrupting ads.
- NO auto-solve hints.
- NO virtual currency, in-app store, daily streak pressure, or push notifications.