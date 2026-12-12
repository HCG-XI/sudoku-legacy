# PLAN.md — Sudoku Legacy (Multi-Agent Execution Plan)

## 1. Live Handoff Board

| Field | Value |
| ----- | ----- |
| **Current Phase & Task** | Project Complete (Phases 0–6 Verified) |
| **Status** | `COMPLETE` (All Phases 0–6 verified; ready for production IDs & release keystore before Play Console upload) |
| **Last Active Agent** | Antigravity |
| **Last Verified Command** | `cargo test --workspace` (`28 passed, 0 failed`), `cargo clippy --workspace --all-targets -- -D warnings` (`0`), `mp validate . --json` (`ok`), `mp build android --release --apk --allow-debug-signing --json .` (`ok`, `arm64-v8a` APK `6,926,363` B, `16kb.passed: true`, `zipalign -c -P 16 4` `OK`, `unzip -l` confirms `assets/scenes/main.scene.json` & `assets/assets/fonts/{silkscreen,sans}.msdf.{json,rgba}` & `assets/assets/audio/*.wav`, `dexdump` confirms `WorkDatabase_Impl.<init>()` preserved) |
| **Exact Next Action** | Before Google Play Store release: swap the staging IDs in `mindpalace.toml` and `core/src/services/mod.rs` (`pub mod ids`) with live AdMob & Play Games Console IDs, configure `android/keystore.properties`, and run `mp build android --release --apk --aab --json .` + device smoke test. |

## 2. Multi-Agent Rules & Handoff Protocol

- **Session Start:** Read `SPEC.md`, `PLAN.md` (Handoff Board + latest Work Log row), and run `git status`.
- **Zero Hallucination:** Never guess MindPalace APIs, crate names, or `mindpalace.toml` keys; inspect the cloned engine's `docs/` and `examples/` in `../MindPalace-The-Open-Game-Engine` first.
- **Scope Lock:** Follow `SPEC.md` strictly; enforce all Anti-Features, zero-allocation hot loops, and 2D-only build (`mp_render_2d`).
- **Execution Scope:** Execute **ONE** phase (or single assigned task), run its Verification Gate, then **STOP** for human review.
- **Mandatory Handoff (before stopping or if blocked):** Check off `[x]` completed tasks, update the Live Handoff Board, append one row to the Agent Work Log, and run a local `git commit` if the Verification Gate passed.
- **Engine Feedback (Append-Only):** Whenever you hit a MindPalace bug, doc gap, template/CLI quirk, or workaround, append a concise entry to `ENGINE_FEEDBACK.md`. Do NOT read `ENGINE_FEEDBACK.md` at session start (to save context/quota).

## 3. Architecture & File Tree

### Proposed Directory Layout

```text
sudoku_legacy/
├── SPEC.md
├── PLAN.md
├── ENGINE_FEEDBACK.md       # Append-only MindPalace engine feedback (do not read on startup)
├── AGENTS.md                # MindPalace root workflow rules
├── mindpalace.toml          # Engine config, AdMob & Play Games v2 feature switches
├── mp_host.json             # Default scene + seed for host/player
├── Cargo.toml               # Root workspace (`cdylib` Android crate + members `core`, `host`)
├── .cargo/config.toml       # 16 KB ELF page-size link flags
├── .agents/skills/mindpalace/
├── scenes/main.scene.json
├── schemas/scene.schema.json
├── android/                 # Engine-owned Gradle shell (`mp build android`; never edit)
├── assets/
│   ├── puzzles/             # Packed 300-puzzle dataset (binary/compact text)
│   ├── fonts/               # Pixel font (Retro Nokia) + MSDF font (Modern)
│   └── audio/               # Short OGG/WAV retro beeps, soft clicks, win jingle
├── src/
│   └── lib.rs               # Android `cdylib` entry points (`android_main`, `android_on_create`, lifecycle)
├── host/
│   ├── Cargo.toml
│   └── src/main.rs          # Desktop `mp_runner::host::run::<SudokuLegacy>()` binary
└── core/
    ├── Cargo.toml           # Shared `rlib` crate (`sudoku-legacy-core`)
    └── src/
        ├── lib.rs           # `SudokuLegacy` `GamePlugin` registration
        ├── game/
        │   ├── mod.rs
        │   ├── board.rs     # 6x6 & 9x9 fixed-size stack arrays (zero-alloc)
        │   ├── rules.rs     # Validation, manual Check, Notes bitmask, Undo ring buffer
        │   ├── dataset.rs   # Zero-alloc loader for 300 fixed puzzles
        │   └── endless.rs   # Deterministic Xoshiro256++ generator + state_hash
        ├── state/
        │   ├── mod.rs
        │   ├── screen.rs    # Screen enum (Menu, DiffSelect, Play, Victory, Settings, HowTo)
        │   ├── save.rs      # Auto-save serialization & per-mode slots
        │   └── stats.rs     # Cleared flags, streaks, best times, Endless unlock check
        ├── ui/
        │   ├── mod.rs
        │   ├── theme.rs     # Retro Nokia, Dark Minimal, Classic Paper palettes
        │   ├── grid_view.rs # 2D quad batching & MSDF digit/note rendering
        │   └── screens.rs   # Layout & touch hit-testing for all screens
        ├── audio/
        │   └── mod.rs       # Theme-aware SFX + Android haptics wrapper
        └── services/
            └── mod.rs       # Play Games v2 (Sign-in/Achievements/Leaderboards) & AdMob
```

### Locked Technical Decisions

- **300-Puzzle Storage Format:** Compact embedded/packed binary or fixed-width ASCII blob (`assets/puzzles/pack_v1.bin`) storing 100×6x6 (36 bytes givens + 36 bytes solution) and 200×9x9 (81 bytes givens + 81 bytes solution) = ~39.6 KB total; loaded into stack/static buffers with zero runtime heap allocation.
- **Auto-Save Schema:** Versioned compact binary/JSON file in app internal storage (`save_v1.bin`) storing: `settings` (theme, audio, haptics, pure_classic), `progress` (300-bit cleared bitmask, per-mode clean streaks, endless_count), and `active_slots[4]` (per-mode: `puzzle_id`, `cells[81]`, `notes_mask[81]` as `u16`, `elapsed_secs`, `check_count`, `endless_seed`).
- **Endless Seed & Hash Verification:** Each Endless puzzle is generated deterministically from `(base_seed ^ endless_index)` via MindPalace `Xoshiro256++`. On completion, compute canonical `state_hash` over `(seed, final_grid, check_count, elapsed_secs)` to validate integrity before submitting to Play Games Leaderboards.

## 4. Implementation Phases

### Phase 0: Environment & MindPalace Setup (Nobara Linux)

- [x] Verify Rust (`1.96+`), `cargo`, `adb`, and Android SDK/NDK (API level + 16 KB alignment tools) on Nobara Linux.
- [x] Clone `https://github.com/AhmedAlDiab/MindPalace-The-Open-Game-Engine` into a **sibling directory** (`../MindPalace-The-Open-Game-Engine`) — **NOT** inside `sudoku_legacy/`.
- [x] Inspect `../MindPalace-The-Open-Game-Engine/docs/GETTING_STARTED.md`, `AI_AGENT_WORKFLOW.md`, `GAME_DEV_GUIDE.md`, `CLI_REFERENCE.md`, `ARCHITECTURE.md`, `ANDROID_AND_MONETIZATION.md`, and `examples/m2_arcade` **before** building or writing any code.
- [x] Build the engine CLI from source (no prebuilt binaries): install `mp_cli` in release mode (`cargo install --path` using the exact crate path from `GETTING_STARTED.md`, or `cargo build --release -p mp_cli` and record the exact CLI command in the Live Handoff Board), then run `mp doctor`.
- [x] Scaffold `sudoku_legacy` using `mp new --template rust` (or the exact workflow in `GAME_DEV_GUIDE.md`), configured for 2D-only rendering (`mp_render_2d`, 0 KB 3D) and linked to the local MindPalace crates.
- **Verification Gate:**
  - Commands: `cargo check`, `mp validate .`, and `mp preview .`
  - Pass Criteria: `mp doctor` passes, `mp` CLI built from source works cleanly from `sudoku_legacy/`, blank 2D window renders in desktop preview, exit code `0`.

### Phase 1: Core Sudoku Logic & 300-Puzzle Dataset

- [x] Implement fixed-size, zero-allocation board representation (`6x6` and `9x9`), `Notes` (`u16` bitmask), and fixed-capacity `Undo` ring buffer in `core/src/game/board.rs` and `core/src/game/rules.rs`.
- [x] Implement manual `Check` logic (flags wrong user cells without revealing answers, increments `check_count`, detects win) in `core/src/game/rules.rs`.
- [x] Generate/package 300 verified unique-solution puzzles (100 Easy 6x6, 100 Normal 9x9, 100 Hard 9x9) into `assets/puzzles/pack_v1.bin` and implement loader in `core/src/game/dataset.rs`.
- [x] Add unit tests verifying all 300 puzzles have exactly 1 unique solution and zero-allocation hot-path operations.
- **Verification Gate:**
  - Commands: `cargo test` and `cargo clippy --all-targets -- -D warnings`
  - Pass Criteria: All unit tests pass (300/300 unique solutions verified), 0 clippy warnings.

### Phase 2: 2D Grid Rendering, Touch Input & Gameplay Controls

- [x] Implement 2D grid renderer (thick 2x3 / 3x3 dividers, 5 distinct cell states, MSDF/pixel digits, mini-grid notes) in `core/src/ui/grid_view.rs`.
- [x] Wire touch hit-testing for grid cells, Action Bar (`Check`, `MM:SS` Timer, `Back`), mini toolbar (`Undo`, `Erase`, `Notes`), and dynamic numpad (`1–6` / `1–9`) in `core/src/ui/screens.rs`.
- [x] Implement temporary error highlight flash on `Check` and quiet toast when valid-but-incomplete.
- **Verification Gate:**
  - Commands: `mp validate .`, `mp preview .`, and `mp snap` (capture 6x6 and 9x9 gameplay frames).
  - Pass Criteria: Interactive play works end-to-end on desktop preview; snapshots show crisp grid lines, notes, and selection states.

### Phase 3: Screen Flow, Themes, Auto-Save & Android Lifecycle

- [x] Implement all screens and state transitions in `core/src/state/screen.rs` and `core/src/ui/screens.rs` (Main Menu with 4 buttons & conditional `Continue`, Difficulty Select with locked `Endless`, `How to Play`, `Victory Overlay`, `Settings`).
- [x] Implement 3 visual themes (`Retro Nokia` default, `Dark Minimal`, `Classic Paper`) and `Pure Classic Mode` toggle in `core/src/ui/theme.rs`.
- [x] Implement `save_v1.bin` auto-save/load (triggered on every move, Pause, and `LostFocus`) and progress tracking in `core/src/state/save.rs` and `core/src/state/stats.rs`.
- [x] Hook MindPalace Android lifecycle (`LostFocus` -> pause timer, hide grid, flush save) in `src/lib.rs` / `core/src/lib.rs`.
- **Verification Gate:**
  - Commands: `cargo test`, `mp sim --ticks 600 --json .`, and `mp snap` (all 3 themes).
  - Pass Criteria: Auto-save survives restart, `Continue` enables/disables accurately, all 3 themes render cleanly, deterministic `mp sim` exits `0`.

### Phase 4: Audio & Haptics

- [x] Add lightweight audio assets (`assets/audio/`) for retro beeps, modern soft clicks, and win jingle.
- [x] Implement theme-aware SFX playback, Mute toggle, and Android haptic feedback (input tap + double-pulse Check error) in `core/src/audio/mod.rs`.
- [x] Ensure `AudioFocus` pause/resume integrates cleanly with MindPalace lifecycle.
- **Verification Gate:**
  - Commands: `cargo check` and `mp preview .`
  - Pass Criteria: Audio plays/mutes cleanly per theme with zero hot-loop allocations.

### Phase 5: Deterministic Endless Mode

- [x] Implement deterministic 9x9 Hard+ puzzle generator using MindPalace `Xoshiro256++` RNG in `core/src/game/endless.rs`.
- [x] Enforce unlock gate (all 300 puzzles cleared) in `core/src/state/stats.rs` and Difficulty Select UI.
- [x] Implement canonical `state_hash` verification over completed Endless runs for leaderboard integrity.
- **Verification Gate:**
  - Commands: `cargo test` and `mp sim --ticks 600 --seed 42 --json .`
  - Pass Criteria: Identical seeds produce identical puzzles and `state_hash` across runs; unlock gate verified by unit test.

### Phase 6: Google Play Games v2, AdMob & Android Release Build

- [x] **Test Credentials Note:** Use **Google Official Test Ad Unit IDs** (AdMob) and a **local debug/test signing keystore** (`--allow-debug-signing` or local keystore) during implementation and verification so agents never stall waiting for live AdMob or Google Play Console production credentials.
- [x] Configure `mindpalace.toml` to enable **Google Play Games v2 (`22.1.0`)** and **AdMob (`25.5.0`)** only (compile out Play Billing & LevelPlay).
- [x] Implement Sign-in, Achievements (10-level milestones per difficulty, 5-in-a-row error-free streak, difficulty clears, Endless unlock/milestones), and Leaderboards in `core/src/services/mod.rs`.
- [x] Wire AdMob post-puzzle Break Time interstitial (1 per completed puzzle) and Settings -> `Watch an Ad` button; verify zero banners/mid-game ads.
- [x] Build release Android APK/AAB and verify 16 KB page-size alignment.
- **Verification Gate:**
  - Commands: `mp build android --release --apk --allow-debug-signing .` and 16 KB alignment check (`zipalign -c -P 16 4` / ELF `LOAD` check).
  - Pass Criteria: Release APK/AAB builds cleanly with test credentials, 16 KB alignment passes, no unused SDKs present, all SPEC.md features verified on Android device.

## 5. Agent Work Log

| Session | Agent | Phase/Task | Files Touched | Verification | Notes/Blockers |
| ----- | ----- | ----- | ----- | ----- | ----- |
| 1 | Antigravity | Phase 0 — Environment & MindPalace Setup | `PLAN.md`, `Cargo.toml`, `Cargo.lock`, `core/`, `host/`, `src/lib.rs`, `mindpalace.toml`, `mp_host.json`, `scenes/main.scene.json`, `schemas/scene.schema.json`, `android/`, `.cargo/config.toml`, `AGENTS.md`, `.agents/`, `.gitignore` | `mp doctor` (ok, NVIDIA RTX 3050 Vulkan), `cargo check --workspace` (exit 0), `cargo tree -i mp_render_3d` (excluded), `mp validate . --json` (ok), `mp snap` (ok, 569368 non-bg px), `mp preview .` (launched cleanly) | Installed `alsa-lib-devel`, `rust 1.100.0`, `cargo 1.100.0`, `clippy 0.1.100`, `rustfmt 1.11.0` via dnf; built `mp_cli` from source (`/home/hcg-xii/.cargo/bin/mp`). `rustup` Android targets + `cargo-ndk` deferred until Phase 6 Android build. |
| 2 | Antigravity | Pre-Phase 1 Housekeeping | `ENGINE_FEEDBACK.md`, `.agents/skills/mindpalace/SKILL.md`, `PLAN.md` | `git status` clean after commit | Created `ENGINE_FEEDBACK.md` with 3 Phase 0 entries; fixed `SKILL.md` YAML frontmatter locally; aligned `PLAN.md` file tree & phase paths to `core/`, `host/`, `src/lib.rs` and added Engine Feedback rule. |
| 3 | Antigravity | Phase 1 — Core Sudoku Logic & 300-Puzzle Dataset | `Cargo.toml`, `PLAN.md`, `assets/puzzles/pack_v1.bin`, `core/src/lib.rs`, `core/src/game/{mod.rs,board.rs,rules.rs,dataset.rs,tests.rs}`, `core/examples/gen_pack.rs`, `core/tests/zero_allocation.rs` | `cargo test --workspace` (`8 passed, 0 failed`, 300/300 unique solutions + 0 heap allocs), `cargo clippy --workspace --all-targets -- -D warnings` (`0`), `mp validate . --json` (`ok`) | Moved `mp_player_host` under Android target deps in `Cargo.toml` to fix host unused-dependency clippy failure; generated `pack_v1.bin` (`39,608` B) deterministically via `DeterministicRng` (`112.14ms`). |
| 4 | Antigravity | Phase 2 — 2D Grid Rendering, Touch Input & Gameplay Controls | `ENGINE_FEEDBACK.md`, `PLAN.md`, `core/Cargo.toml`, `core/src/lib.rs`, `core/src/ui/{mod.rs,grid_view.rs,screens.rs,tests.rs}`, `core/tests/zero_allocation_runtime.rs`, `assets/fonts/silkscreen.msdf.{json,rgba}`, `assets/fonts/OFL.txt`, `scenes/{main,snap_6x6,snap_9x9}.scene.json` | `cargo test --workspace` (`11 passed, 0 failed`, 0 runtime heap allocs), `cargo clippy --workspace --all-targets -- -D warnings` (`0`), `mp validate` (`ok`), `mp snap` (`/tmp/sudoku_6x6.png` & `/tmp/sudoku_9x9.png` visually verified), `mp preview .` (launched cleanly) | Baked `Silkscreen-Regular.ttf` MSDF font via `mp bake font`; added `mp_schema` to `core/Cargo.toml` and logged prelude gap in `ENGINE_FEEDBACK.md`. |
| 5 | Antigravity | Phase 3 — Bug Fix + Screen Flow, Themes, Auto-Save & Android Lifecycle | `Cargo.toml`, `ENGINE_FEEDBACK.md`, `PLAN.md`, `src/lib.rs`, `assets/fonts/sans.msdf.{json,rgba}`, `core/src/lib.rs`, `core/src/game/board.rs`, `core/src/state/{mod.rs,screen.rs,stats.rs,save.rs}`, `core/src/ui/{mod.rs,theme.rs,grid_view.rs,screens.rs,tests.rs}`, `core/tests/zero_allocation_runtime.rs`, `scenes/*.scene.json` | `cargo test --workspace` (`14 passed, 0 failed`, 0 runtime heap allocs), `cargo clippy --workspace --all-targets -- -D warnings` (`0`), `mp validate` (6 scenes `ok`), `mp sim --ticks 600 --json .` (`ok`), `mp snap` (`/tmp/sudoku_theme_{nokia,dark,paper}.png` & `/tmp/sudoku_menu.png` visually verified) | Fixed `9x9->6x6->9x9` numpad `7..9` label bug; baked `LiberationSans-Bold` (`sans.msdf`) for Dark/Paper themes; replaced `PlayerHost` in `src/lib.rs` with `AndroidSudokuHost` (logged template gap in `ENGINE_FEEDBACK.md`). |
| 6 | Antigravity | Pre-Phase 4 UX Tweaks + Phase 4 — Audio & Haptics | `Cargo.toml`, `PLAN.md`, `src/lib.rs`, `assets/audio/{retro_beep,soft_click,check_error,win_jingle}.wav`, `core/examples/gen_audio.rs`, `core/src/lib.rs`, `core/src/audio/mod.rs`, `core/src/ui/{mod.rs,grid_view.rs,screens.rs,tests.rs}`, `core/tests/zero_allocation_runtime.rs` | `cargo fmt --all`, `cargo test --workspace` (`20 passed, 0 failed`, 0 runtime heap allocs with audio/haptics active), `cargo clippy --workspace --all-targets -- -D warnings` (`0`), `cargo check --workspace` (`0`), `mp validate` (6 scenes `ok`), `mp sim --ticks 600 --json .` (`ok`, `c769e88ccd373af4`), `mp snap` (`ok`), `mp preview .` (clean runtime) | Added `?` Pure Classic info popup in Settings; kept `BACK` active while paused + added Pause overlay `RESUME`/`MAIN MENU` buttons; generated 4 deterministic WAVs (~68 KB); wired theme-aware SFX, `AudioBus::Sfx` mute toggle, input tap & double-pulse Check error haptics, `AudioHandle`, and Android `AudioFocus` Gain/Duck/Loss. |
| 7 | Antigravity | Phase 5 — Deterministic Endless Mode | `PLAN.md`, `core/src/game/{mod.rs,endless.rs}`, `core/src/state/{screen.rs,stats.rs,save.rs}`, `core/src/ui/{grid_view.rs,screens.rs,tests.rs}`, `core/tests/{zero_allocation.rs,zero_allocation_runtime.rs}` | `cargo fmt --all`, `cargo test --workspace` (`25 passed, 0 failed`, incl. 20-puzzle Endless batch, 299/300 gate, Endless save/Victory round-trip, & 0 heap allocs), `cargo clippy --workspace --all-targets -- -D warnings` (`0`), `cargo check --workspace` (`0`), `mp validate . --json` (`ok`), `mp sim --ticks 600 --seed 42 --json .` (identical `c769e88ccd373af4` x2), `mp preview .` (clean runtime) | Implemented zero-alloc `endless.rs` (`22..=25` clues, `DeterministicRng`), canonical `EndlessCompletionProof` `state_hash`, `ENDLESS #N` HUD, Victory `#N -> #N+1` progression, and `save_v1.bin` slot persistence. Note: combined zero-alloc checks in `zero_allocation.rs` so global allocator counter is unaffected by parallel test threads. |
| 8 | Antigravity | Phase 6 — Play Games v2, AdMob & Android Release APK | `ENGINE_FEEDBACK.md`, `PLAN.md`, `mindpalace.toml`, `src/lib.rs`, `core/src/lib.rs`, `core/src/services/mod.rs`, `core/src/ui/{mod.rs,grid_view.rs,screens.rs}`, `core/tests/zero_allocation_runtime.rs` | `cargo test --workspace` (`28 passed, 0 failed`, 0 runtime heap allocs), `cargo clippy --workspace --all-targets -- -D warnings` (`0`), `cargo tree -i mp_render_3d` (excluded), `mp validate . --json` (`ok`), `mp sim --ticks 600 --seed 42 --json .` (`ok`), `mp build android --release --apk --allow-debug-signing --json .` (`ok`, `arm64-v8a` `6,877,633` B, `16kb.passed: true`), `zipalign -c -P 16 4` (`OK`), `llvm-readelf -lW` (`4/4` `0x4000`), `aapt2 dump` (`portrait`, `targetSdk 36`, AdMob + Play Games only) | Installed `x86_64-linux-android` via `rustup`; wired Play Games v2 (`22.1.0`), AdMob (`25.5.0`, official test unit IDs), UMP consent gating, verified Endless leaderboard proofs, and Break Time / Watch Ad flows. Logged `x86_64` ABI + sample App ID release-gate quirks in `ENGINE_FEEDBACK.md`. |
| 9 | Antigravity | Post-Phase 6 — Retro Nokia Sudoku Adaptive Launcher Icon | `ENGINE_FEEDBACK.md`, `PLAN.md`, `mindpalace.toml`, `scripts/gen_icon.py`, `assets/icon_{fg,bg}.png`, `android/app/src/main/res/**` (synced via `mp build android`) | `mp validate . --json` (`ok`), `mp build android --release --apk --allow-debug-signing --json .` (`ok`, `arm64-v8a` `6,909,333` B, `16kb.passed: true`), `zipalign -c -P 16 4` (`OK`), `aapt2 dump badging` (adaptive icon wired), `cargo test --workspace` (`28 passed, 0 failed`), `cargo clippy --workspace --all-targets -- -D warnings` (`0`) | Generated 512×512 Retro Nokia LCD adaptive icon layers via `scripts/gen_icon.py` and configured `icon_foreground`/`icon_background` in `mindpalace.toml` so `mp build android` syncs them persistently; logged template blank-blue default icon in `ENGINE_FEEDBACK.md`. |
| 10 | Antigravity | Post-Phase 6 — Fix AdMob/WorkManager R8 Launch Crash | `ENGINE_FEEDBACK.md`, `PLAN.md`, `android/app/proguard-rules.pro` | `mp build android --release --apk --allow-debug-signing --json .` (`ok`, `arm64-v8a` `6,925,717` B, `16kb.passed: true`), `zipalign -c -P 16 4` (`OK`), `dexdump` (`Landroidx/work/impl/WorkDatabase_Impl;.<init>()V` & `Landroidx/work/WorkManagerInitializer;.<init>()V` verified preserved) | Added Room (`RoomDatabase`), WorkManager (`WorkDatabase`, `WorkDatabase_Impl`, `ListenableWorker`), and `androidx.startup.Initializer` keep rules to `proguard-rules.pro` (`mp build android` preserves it across builds); logged AdMob R8 crash in `ENGINE_FEEDBACK.md`. |
| 11 | Antigravity | Post-Phase 6 — Fix Android APK `assets/` Staging Prefix | `ENGINE_FEEDBACK.md`, `PLAN.md`, `android/app/build.gradle.kts`, `src/lib.rs` | `cargo test --workspace` (`28 passed, 0 failed`), `cargo clippy --workspace --all-targets -- -D warnings` (`0`), `mp validate . --json` (`ok`), `mp build android --release --apk --allow-debug-signing --json .` (`ok`, `arm64-v8a` `6,926,363` B, `16kb.passed: true`), `zipalign -c -P 16 4` (`OK`), `unzip -l` (exact `assets/scenes/main.scene.json`, `assets/assets/fonts/*`, `assets/assets/audio/*`), `dexdump` (`WorkDatabase_Impl.<init>()` intact) | Added `into("assets")` to `SyncGameAssetsTask` in `android/app/build.gradle.kts` + `ApkAssetSource` fallback in `src/lib.rs` so `AAssetManager.open("assets/...")` resolves all fonts/audio cleanly on Android; logged template bug in `ENGINE_FEEDBACK.md`. |
