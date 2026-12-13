<img align="left" width="96" height="96" src="docs/media/icon.png" alt="Sudoku Legacy Icon" />
<h1>Sudoku Legacy</h1>
<p><em>Pure-Rust, zero-allocation Android Sudoku built on the MindPalace Engine — shipping AdMob, Play Games v2, MSDF typography, audio SFX, and 300+ puzzles in a 6.61 MiB release APK.</em></p>
<br clear="left"/>

[![Rust](https://img.shields.io/badge/Rust-2024%20Edition-orange?logo=rust)](https://www.rust-lang.org/)
[![MindPalace Engine](https://img.shields.io/badge/Engine-MindPalace-1B3B2B)](https://github.com/AhmedAlDiab/MindPalace-The-Open-Game-Engine)
[![Android APK](https://img.shields.io/badge/Android%20APK-6.61%20MiB%20(arm64--v8a)-3DDC84?logo=android)](../../releases)
[![Runtime Allocations](https://img.shields.io/badge/Runtime%20Allocs-0%20bytes%20%2F%20tick-brightgreen)](#engineering--footprint-breakdown)
[![16 KB Page Size](https://img.shields.io/badge/Android%2015%2B-16%20KB%20Aligned-blue)](#engineering--footprint-breakdown)
[![Tests](https://img.shields.io/badge/Tests-28%20Passing-success)](#building-from-source)

---

## Overview & The 6.6 MB Story

Most mobile Sudoku games built on general-purpose engines ship **50–60 MB** binaries just to render an interactive 9×9 grid—often paired with banner ads, 3-mistake "lives" timers, and aggressive pop-ups.

**Sudoku Legacy** takes the opposite approach:
- Written end-to-end in **pure Rust** using **[MindPalace — The Open Game Engine](https://github.com/AhmedAlDiab/MindPalace-The-Open-Game-Engine)** with **2D-only rendering** (`mp_render_2d`, `0 KB` 3D code).
- Ships as a complete, production-structured Android `arm64-v8a` release APK in just **6.61 MiB (`6,926,363` bytes)** — *even with* Google Mobile Ads (`play-services-ads:25.5.0`), UMP consent, and Google Play Games Services v2 (`22.1.0`) compiled in (`libsudoku_legacy.so` itself is **`3.82 MiB`**).
- Designed for **zero visual clutter** and **manual verification**: no auto-error punishment, no lives/hearts, no banner ads, and no mid-puzzle ad interruptions.

---

## Visual Showcase

| Main Menu | Retro Nokia (Default) | Dark Minimal | Classic Paper |
| :---: | :---: | :---: | :---: |
| <img src="docs/media/menu.png" width="220" alt="Sudoku Legacy Main Menu" /> | <img src="docs/media/theme_nokia.png" width="220" alt="Retro Nokia Theme" /> | <img src="docs/media/theme_dark.png" width="220" alt="Dark Minimal Theme" /> | <img src="docs/media/theme_paper.png" width="220" alt="Classic Paper Theme" /> |
| *4-button hub & conditional `Continue`* | *Silkscreen pixel MSDF + inverted focus* | *AMOLED dark + clean Sans MSDF* | *Warm ink-on-paper readability* |

---

## Key Features

- **300 Verified Campaign Puzzles (`pack_v1.bin`)**
  - **Easy (`6×6`, `2×3` boxes):** 100 puzzles with digits `1–6`.
  - **Normal (`9×9`, `3×3` boxes):** 100 puzzles with digits `1–9`.
  - **Hard (`9×9`, `3×3` boxes):** 100 fewer-clue puzzles.
  - Every puzzle is verified at build and test time by our stack-only bitmask MRV solver to have **exactly 1 unique solution**.
- **Deterministic Endless Mode (`300/300` Unlock Gate)**
  - Locked with a clear `LOCKED X/300` indicator until all 300 campaign puzzles are cleared.
  - Generates infinite unique-solution Hard+ `9×9` puzzles (`22–25` clues) on the fly with zero heap allocations using MindPalace `DeterministicRng` (`Xoshiro256++`), keyed deterministically by Endless index.
  - Produces a tamper-evident `EndlessCompletionProof` + canonical 64-bit `state_hash` (`SLEN1`) verified before leaderboard submission.
- **3 Distinct Visual Themes + Pure Classic Mode**
  - **Retro Nokia** (default): classic Nokia LCD green palette, baked `Silkscreen` pixel MSDF font, inverted active cell selection, and square-wave retro keypad beeps.
  - **Dark Minimal** & **Classic Paper**: baked `LiberationSans-Bold` MSDF font and soft tactile click SFX.
  - **Pure Classic Mode:** hides modern row, column, box, and same-number highlights for raw classic play, paired with an inline `?` info explanation in Settings.
- **Tactile Gameplay Ergonomics & Android Lifecycle**
  - Manual **`Check`** action flashes incorrect user-entered cells temporarily (`1.5s`) without revealing answers, or shows a quiet `LOOKS GOOD SO FAR!` confirmation toast when valid-but-incomplete.
  - **`Notes`** (`u16` mini-grid pencil marks), **256-step `UndoRing`**, **`Erase`**, dynamic numpad (`1–6` / `1–9`), and an in-game **`Pause`** overlay (`RESUME` / `MAIN MENU` / active `BACK`) that hides the grid to prevent peeking while paused.
  - Android `LostFocus` / `Pause` / `Stop` automatically pauses the timer, hides the grid, flushes internal storage, and manages `AudioFocus` (gain/duck/loss) cleanly.
  - Android haptic primitives via `VibrationEffect`: subtle tick on inputs and a two-pulse thud on `Check` mismatches.
- **Fixed-Size Checksummed Auto-Save (`save_v1.bin`)**
  - Instant **`1,148`-byte** binary serialization (`FNV-1a` checksummed) persisted via MindPalace encrypted Android storage on every move, pause, and focus loss—storing preferences, 300-bit campaign completion bitmask, clean-solve streaks, best clear times, and 4 independent in-progress difficulty slots.
- **Non-Intrusive Services Integration**
  - **AdMob (`25.5.0`) + UMP:** strictly zero banners and zero mid-game interruptions—at most 1 post-puzzle **Break Time** interstitial after solving a puzzle, plus an optional `Watch an Ad` button in `Settings`. Currently configured with **Google Official Test Ad Unit IDs** (`ca-app-pub-3940256099942544/...`) and staging Play Games config.
  - **Google Play Games v2 (`22.1.0`):** Sign-in, 10-level milestone achievements, 5-in-a-row clean-solve streaks, 100/100 tier completion badges, Endless unlock/milestones, and fastest-time / Endless leaderboards.

---

## Engineering & Footprint Breakdown

| Metric | Measured Value | Notes |
|---|---|---|
| **Android Release APK (`arm64-v8a`)** | **`6,926,363` B (`6.61 MiB`)** | Includes AdMob SDK `25.5.0`, UMP `4.0.0`, Play Games v2 `22.1.0`, fonts, audio, & 300 puzzles |
| **Native Rust Library (`libsudoku_legacy.so`)** | **`4,001,112` B (`3.82 MiB`)** | `lto = "fat"`, `opt-level = "z"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"` |
| **Android 15+ 16 KB Compliance** | **Passed (`4/4 LOAD` @ `0x4000`)** | Verified with NDK `llvm-readelf -lW` + `zipalign -c -P 16 4` (`ZIPALIGN_OK`) |
| **Android SDK Targets** | **`minSdk 27` / `targetSdk 36`** | Portrait-locked (`screenOrientation`), adaptive launcher icon (`anydpi-v26` + `xxhdpi` fallback) |
| **300-Puzzle Campaign Pack (`pack_v1.bin`)** | **`39,608` B (`38.7 KiB`)** | Embedded binary: 100× `6×6` + 200× `9×9` givens & solutions |
| **Audio Assets (`assets/audio/*.wav`)** | **`69,968` B (`68.3 KiB`)** | 4 deterministic 48 kHz PCM16 WAVs decoded once at startup |
| **Binary Auto-Save (`save_v1.bin`)** | **`1,148` B fixed** | Stack-serialized with `FNV-1a` integrity verification |
| **Runtime Heap Allocations** | **`0 bytes` over 600 ticks** | Enforced by custom `GlobalAlloc` test guards (`zero_allocation`, `zero_allocation_runtime`) |
| **3D Engine Overhead (`mp_render_3d`)** | **`0 KB` (Excluded)** | Verified absent via `cargo tree -i mp_render_3d` |
| **Automated Test Suite** | **`28 passed, 0 failed`** | 26 unit tests (incl. 300+20 puzzle uniqueness & UX regressions) + 2 allocation guards |

---

## Architecture Overview

```text
sudoku_legacy/
├── mindpalace.toml          # Engine config, Play Games v2 + AdMob switches, portrait & icon metadata
├── Cargo.toml               # Root workspace (`cdylib` Android crate + `core` and `host` members)
├── .cargo/config.toml       # 16 KB ELF alignment & --gc-sections Android linker flags
├── src/lib.rs               # Android `cdylib` entry points, AudioFocus, Services, Storage, ApkAssetSource
├── host/src/main.rs         # Desktop preview/headless runner (`mp_runner::host::run::<SudokuLegacy>()`)
├── core/
│   ├── examples/            # Deterministic offline generators (`gen_pack.rs`, `gen_audio.rs`)
│   ├── tests/               # Custom `GlobalAlloc` 0-allocation verification guards
│   └── src/
│       ├── lib.rs           # `SudokuLegacy` `GamePlugin` & fixed-stage systems
│       ├── game/            # Zero-alloc Board (`[u8; 81]`), UndoRing, MRV solver, pack loader, Endless RNG
│       ├── state/           # Screen enum, 1,148-byte `save_v1.bin` codec, stats & 300-bit progress mask
│       ├── ui/              # Theme palettes, 2D quad/MSDF pool (`grid_view.rs`), touch hit-testing (`screens.rs`)
│       ├── audio/           # Embedded WAV `ClipBank`, theme-aware SFX, mute & 2-pulse haptic queue
│       └── services/        # Centralized Play Games v2 + AdMob Test IDs & consent-gated command queue
├── assets/
│   ├── puzzles/pack_v1.bin  # Packed 300 unique-solution campaign puzzles
│   ├── fonts/               # Baked Silkscreen (pixel) & LiberationSans (modern) MSDF atlases
│   ├── audio/               # retro_beep.wav, soft_click.wav, check_error.wav, win_jingle.wav
│   └── icon_{fg,bg}.png     # 512x512 Retro Nokia adaptive launcher icon sources
├── scenes/                  # Strict JSON scenes (`main.scene.json` + theme/grid snapshot test scenes)
└── android/                 # MindPalace Gradle shell + R8 keep rules + synced adaptive icon resources
```

---

## Download & Try on Android

Download **`app-arm64-v8a-release.apk`** from the **[GitHub Releases](../../releases)** page and install on Android 8.1+ (API 27+, `arm64-v8a`):

```bash
adb install -r app-arm64-v8a-release.apk
```

> **Note on AdMob & Play Games Configuration:** Public release APKs are currently signed with `--allow-debug-signing` and wired with **Google's Official Test Ad Unit IDs** in [`core/src/services/mod.rs`](core/src/services/mod.rs) and staging App IDs in [`mindpalace.toml`](mindpalace.toml) so the app launches offline and displays test ads cleanly without a Play Console production account.

---

## Building from Source

### Prerequisites
- Rust toolchain via `rustup` (tested with `rustc 1.100.1`), plus Android targets & `cargo-ndk`:
  ```bash
  rustup target add aarch64-linux-android x86_64-linux-android
  cargo install cargo-ndk
  ```
- Android SDK (`compileSdk 36`, `build-tools 36.0.0`), NDK (`28.2.13676358`), and JDK 17 (`export ANDROID_NDK_HOME="$HOME/Android/Sdk/ndk/28.2.13676358"`).
- System audio headers on Linux (`alsa-lib-devel` on Fedora/Nobara, `libasound2-dev pkg-config` on Debian/Ubuntu).
- Clone **[MindPalace — The Open Game Engine](https://github.com/AhmedAlDiab/MindPalace-The-Open-Game-Engine)** in the **sibling directory** next to this repository and install `mp_cli`:
  ```bash
  git clone https://github.com/AhmedAlDiab/MindPalace-The-Open-Game-Engine.git ../MindPalace-The-Open-Game-Engine
  cargo install --path ../MindPalace-The-Open-Game-Engine/crates/mp_cli
  git clone https://github.com/<your-username>/sudoku-legacy.git sudoku_legacy
  cd sudoku_legacy
  ```

### Test, Preview & Build APK

```bash
# Run all 28 unit + zero-allocation tests and strict clippy checks
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Validate MindPalace scenes, run deterministic 600-tick sim, or launch desktop preview
mp validate . --json
mp sim --ticks 600 --seed 42 --json .
mp preview .

# Build 16 KB aligned Android Release APK (local test signing)
mp build android --release --apk --allow-debug-signing --json .
```

To build a Play Store production release (`.apk` / `.aab`), swap the staging IDs in [`mindpalace.toml`](mindpalace.toml) (`admob_app_id`, `play_games_app_id`) and [`core/src/services/mod.rs`](core/src/services/mod.rs) (`pub mod ids`), configure `android/keystore.properties`, and run:

```bash
mp build android --release --apk --aab --json .
```

---

## Credits & Engine Attribution

- **Engine:** Built with **[MindPalace — The Open Game Engine](https://github.com/AhmedAlDiab/MindPalace-The-Open-Game-Engine)**, created by **[@AhmedAlDiab](https://github.com/AhmedAlDiab)**.
- **Engine Feedback Loop:** Real-world template, AdMob R8 full-mode minification, and Android APK asset staging findings discovered while shipping Sudoku Legacy are documented in [`ENGINE_FEEDBACK.md`](ENGINE_FEEDBACK.md) to help upstream engine improvements.
- **Typography:** Pixel font rendered using `Silkscreen` ([`assets/fonts/OFL.txt`](assets/fonts/OFL.txt)); modern themes rendered using `Liberation Sans Bold`, baked to MSDF atlases via `mp bake font`.
