# ENGINE_FEEDBACK.md — MindPalace Engine Feedback Log

> **Append-Only:** Log **only** MindPalace engine issues here (bugs, doc gaps, CLI/template quirks, API friction, Linux/Android toolchain issues) — **never** Sudoku Legacy game logic bugs.
> **Session Rule:** Do **not** read this file at session start (saves context/quota); append new entries only when encountered.

## Entry Template

```markdown
### [YYYY-MM-DD] <Short Title>
- **Phase & Agent:** Phase X — <Agent>
- **Area:** `CLI` | `Template` | `Docs` | `API` | `Render2D` | `Audio` | `Android` | `Build`
- **Issue & Exact Command/Error:** <What happened, exact command, and exact error/warning text>
- **Workaround / Fix Applied:** <Local workaround or fix, if any>
- **Suggested Engine Improvement:** <Actionable fix for MindPalace upstream>
```

---

## Logged Issues

### [2026-12-12] Generated `mindpalace/SKILL.md` missing YAML frontmatter
- **Phase & Agent:** Phase 0 — Antigravity
- **Area:** `Template`
- **Issue & Exact Command/Error:** `mp new ... --template rust` generates `.agents/skills/mindpalace/SKILL.md` starting directly with `# MindPalace skill pack — routing table` instead of YAML frontmatter (`---` with `name` and `description`). Antigravity fails to load it with:
  `failed to decode frontmatter: yaml: unmarshal errors: line 1: cannot unmarshal !!str '' into workflowparse.WorkflowFile`
- **Workaround / Fix Applied:** Prepended valid YAML frontmatter (`name: mindpalace` and `description`) to `.agents/skills/mindpalace/SKILL.md` locally. Note: modifying `.agents/skills/mindpalace/SKILL.md` causes `mp doctor --api-diff` to report drift until fixed upstream.
- **Suggested Engine Improvement:** Emit valid YAML frontmatter (`---` with `name: mindpalace` and `description`) at the top of `SKILL.md` in `crates/mp_cli/src/agent_pack.rs`.

### [2026-12-12] `mp new --template rust` triggers unused-dependency warning for `mp_player_host` on host
- **Phase & Agent:** Phase 0 — Antigravity
- **Area:** `Template` / `Build`
- **Issue & Exact Command/Error:** `mp new ... --template rust` adds `mp_player_host` to unconditional `[dependencies]` in root `Cargo.toml`, even though `src/lib.rs` only uses `mp_player_host::PlayerHost` inside `#[cfg(target_os = "android")]`. Running `cargo check --workspace` on Linux host emits:
  `warning: unused dependency 'mp_player_host'` (`cargo::unused_dependencies`), which conflicts with `cargo clippy --all-targets -- -D warnings`.
- **Workaround / Fix Applied:** Left `Cargo.toml` untouched in Phase 0; noted for Phase 1 (either move `mp_player_host` under `[target.'cfg(target_os = "android")'.dependencies]` or scope Clippy invocations).
- **Suggested Engine Improvement:** Generate `mp_player_host` under `[target.'cfg(target_os = "android")'.dependencies]` (alongside `mp_android`) in `crates/mp_cli/src/scaffold.rs`.

### [2026-12-12] Linux/Nobara setup gaps (`alsa-lib-devel` docs & `ANDROID_NDK_HOME` detection)
- **Phase & Agent:** Phase 0 — Antigravity
- **Area:** `Docs` / `Build` / `CLI`
- **Issue & Exact Command/Error:**
  1. `docs/GETTING_STARTED.md` documents Debian/Ubuntu `libasound2-dev` + `pkg-config` for `mp_audio`/`cpal`, but omits Fedora/Nobara (`alsa-lib-devel`), causing `alsa-sys` build to fail with `Package 'alsa' not found`.
  2. `mp doctor` reports `android ndk: not configured` unless `ANDROID_NDK_HOME` is explicitly exported, even when `$ANDROID_HOME/ndk/28.2.13676358` exists.
- **Workaround / Fix Applied:** Installed `alsa-lib-devel` via `dnf` and exported `ANDROID_NDK_HOME=/home/hcg-xii/Android/Sdk/ndk/28.2.13676358` when invoking `mp doctor`.
- **Suggested Engine Improvement:** Document Fedora/Nobara package names (`alsa-lib-devel`) in `docs/GETTING_STARTED.md`, and auto-detect `$ANDROID_HOME/ndk/*` (matching Gradle's fallback) in `mp doctor` (`crates/mp_cli/src/main.rs`).
