# macOS Build & Verification Handover

This document hands off Scrawl from a verified Windows build to a Mac machine
(or another Gemini session running on macOS) to compile, visually verify, and
polish the macOS build.

## Current state (verified on Windows)

- **Branch:** `master`
- **Completed & verified on Windows (`x86_64-pc-windows-msvc`):**
  - Phase 0 reproducible baseline.
  - Phase 1 data-safety persistence (`src-tauri/src/storage.rs` and
    `src/lib/persistence.js`): typed settings/results, atomic temp-file + sync +
    rename writes, flush on window close and `Cmd/Ctrl+S`, visible retryable
    load/save error banners, non-destructive migration from
    `~/.fromscratch/content.txt`, and `--portable`, `--portable <DIR>`,
    `--portable=<DIR>`.
  - Editor fixes (`src/lib/editorCommands.js`, `src/App.svelte`): fixed
    `indentWithTab` placement in `keymap.of([...])`, `toggleFold` for
    fold/unfold, `insertNewlineKeepIndent` on `Enter`, deduplicated multi-cursor
    checkbox toggling, window-level app shortcuts, and drag-drop/reload guards.
  - Automated tests: `npm test` (7 frontend tests) and
    `cargo test --locked --manifest-path src-tauri/Cargo.toml` (6 Rust tests).
  - Windows release binary (`src-tauri/target/release/scrawl.exe`) built,
    tested interactively on Windows, and confirmed fast and responsive.

## macOS support already wired up (needs Mac build + visual check)

All Rust macOS code was written against `tauri 2.11.5` and compile-checked
with `cargo check` and `cargo clippy` on Windows, but has **not** yet been
compiled or visually tested on macOS:

1. **Platform-specific Tauri config (`src-tauri/tauri.macos.conf.json`):**
   - Tauri v2 automatically merges `tauri.macos.conf.json` on macOS builds.
   - Enables `transparent: true`, `titleBarStyle: "Overlay"`, and
     `hiddenTitle: true` for macOS while keeping base `src-tauri/tauri.conf.json`
     opaque (`transparent: false`, `backgroundColor: "#002b36"`) for
     Windows/Linux (`macOSPrivateApi: true` stays in `tauri.conf.json` to match
     the `macos-private-api` Cargo feature validated by `tauri-build`).
2. **Native macOS menu (`src-tauri/src/lib.rs` → `build_macos_menu`):**
   - Installed when `cfg!(target_os = "macos")` in `.setup(...)`.
   - Includes **Scrawl** (About, Hide, Hide Others, Show All, Quit), **Edit**
     (Undo, Redo, Cut, Copy, Paste, Select All — needed for native WKWebView
     clipboard shortcuts), and **Window** (Minimize, Fullscreen, Close Window).
   - **Quit Scrawl** (`Cmd+Q`) routes through `window.close()` in
     `on_menu_event` so the frontend's `onCloseRequested` handler flushes any
     pending autosave before exiting.
3. **Vibrancy & window theme sync (`src-tauri/src/lib.rs`, `src/App.svelte`):**
   - `set_window_theme` sets `Theme::Light` / `Theme::Dark` and (on macOS)
     applies `Effect::HudWindow` with `EffectState::FollowsWindowActiveState`.
   - Initial theme is read from `settings.json` in `run()` and applied before
     `window.show()` to avoid a flash on startup.
4. **macOS CSS & drag region (`src/App.svelte`, `src/app.css`, `src/theme.js`):**
   - Adds `.platform-darwin` to `<html>` on macOS so `body`/`#app` become
     transparent, `.scrawl-root` uses translucent `rgba(0, 43, 54, 0.35)`,
     opaque top/bottom fade masks are disabled, and `FiraCode-Retina` is used.
   - Renders `<div class="titlebar" data-tauri-drag-region>` on macOS and adds
     `core:window:allow-start-dragging` to `src-tauri/capabilities/default.json`.

## Prerequisites on macOS

- Xcode Command Line Tools (`xcode-select --install`)
- Node.js 20.19+ and `npm`
- Current stable Rust toolchain (`rustup`, `cargo`)

## Build & run commands on macOS

1. Pull the latest changes and install locked dependencies:
   ```sh
   npm ci
   ```
2. Run automated tests and Rust checks first:
   ```sh
   npm test
   npm run build
   cargo test --locked --manifest-path src-tauri/Cargo.toml
   cargo clippy --locked --all-targets --manifest-path src-tauri/Cargo.toml
   ```
3. Launch in dev mode for quick visual iteration:
   ```sh
   npm run tauri dev
   ```
4. Build the macOS `.app` and `.dmg` bundles:
   ```sh
   npx tauri build
   ```
   Output artifacts appear under:
   - `src-tauri/target/release/bundle/macos/Scrawl.app`
   - `src-tauri/target/release/bundle/dmg/`
   (Or run `npx tauri build --no-bundle` for a fast unpackaged release binary at
   `src-tauri/target/release/scrawl`.)

> **Note:** Unsigned local builds may trigger Gatekeeper if moved/shared. For
> local testing you can launch directly from `target/release/bundle/macos/Scrawl.app`
> or run `xattr -cr /path/to/Scrawl.app` if quarantined.

## macOS verification checklist

Please verify these Mac-specific behaviors and tweak if needed:

- [ ] **Startup & compilation:** Clean build with zero Rust/Clippy warnings and
      clean window appearance (no white flash, no console errors).
- [ ] **Titlebar & drag region:** Traffic-light buttons do not collide with the
      first line of text (`.cm-scroller` currently uses `paddingTop: '3rem'` in
      `src/theme.js`), and dragging the top `1.5rem` strip moves the window.
- [ ] **Vibrancy & light/dark toggle (`Cmd+I`):**
  - Check dark mode readability over desktop wallpaper with
    `Effect::HudWindow` + `rgba(0, 43, 54, 0.35)`.
  - Check light mode (`Cmd+I`): `.scrawl-root` currently applies CSS
    `filter: invert(100%) ...` on top of `Theme::Light` + `Effect::HudWindow`.
    Verify contrast/appearance looks good; if vibrancy washes out or clashes
    with the CSS filter, tune the `.platform-darwin` alpha or vibrancy material
    (e.g., `Effect::UnderWindowBackground` or `Effect::Sidebar`).
- [ ] **Native Edit shortcuts:** Verify `Cmd+C`, `Cmd+V`, `Cmd+X`, `Cmd+A`,
      `Cmd+Z`, `Shift+Cmd+Z` work inside the editor, search panel (`Cmd+F`), and
      go-to-line input (`Cmd+G`).
- [ ] **Quit & close flush:** Type text and immediately press `Cmd+Q`, `Cmd+W`,
      or choose **Scrawl → Quit Scrawl** within 500ms; relaunch and verify the
      text was saved. Also confirm closing the window exits cleanly instead of
      hanging.
- [ ] **Fullscreen:** Test `F11`, macOS green fullscreen button / `Ctrl+Cmd+F`,
      and `Esc` to exit fullscreen (while confirming `Esc` still closes
      shortcuts/search/go-to-line first).
- [ ] **Core shortcuts:** Checkboxes (`Cmd+/` and `Cmd+L`), fold/unfold
      (`Cmd+K`, `Cmd+[`, `Cmd+]`), move line (`Cmd+Up/Down`), delete line
      (`Cmd+D`), zoom (`Cmd+=`/`-`/`0`), `Cmd+S`, and `F1`.
- [ ] **Storage modes:** Test normal mode (`~/.scrawl/content.txt`), portable
      mode (`./scrawl --portable ./test-notes`), and legacy migration if
      `~/.fromscratch/content.txt` is present.

## Guardrails (do not regress Windows)

- Keep `transparent: false` and `backgroundColor: "#002b36"` in
  `src-tauri/tauri.conf.json`; put macOS-only window/private-API config in
  `src-tauri/tauri.macos.conf.json`.
- Keep all macOS-only CSS scoped under `.platform-darwin`.
- Keep `npm test`, `npm run build`, `cargo test --locked`, and
  `cargo clippy --locked --all-targets` green after any macOS tweaks.
