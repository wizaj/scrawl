# Scrawl rewrite continuation plan

## Current state

- Working branch: `master` (synced with `origin/master`; renaming the remote
  default branch to `main` remains optional under Phase 4)
- Stack: Tauri 2, Svelte 5, CodeMirror 6, and Vite 6
- Latest verification on Windows (`x86_64-pc-windows-msvc`):
  - `npm test` passes (7 frontend unit tests)
  - `npm run build` passes
  - `cargo test --locked` passes (6 Rust storage unit tests)
  - `cargo clippy --locked --all-targets` passes cleanly
  - Standalone Windows release binary builds and smoke-tests cleanly at
    `src-tauri/target/release/scrawl.exe`

## Audit findings

### Release blockers

1. There is no CI workflow or end-to-end smoke test yet (unit tests for core
   storage and editor logic are now in place).
2. ~~Frontend persistence errors are swallowed~~ — resolved in Phase 1.
3. ~~Content and settings writes are direct replacements~~ — resolved in Phase 1
   with atomic temp-file + rename writes.

### Parity gaps

The rewrite covers the core editor experience, Phase 1 data safety, and initial
macOS window/menu/vibrancy wiring, but it does not yet match the legacy
application completely:

- folded sections are not restored between launches;
- window bounds and maximized state are not restored;
- single-instance behavior is absent;
- update messaging is absent;
- macOS vibrancy, overlay titlebar, and native menu bar are implemented in code
  and ready for build/visual verification on macOS (see [MACOS_HANDOVER.md](./MACOS_HANDOVER.md));
- external-link handling has not been verified.

### Repository and delivery gaps

- There is no documented migration path from legacy
  `~/.fromscratch/content.txt` to `~/.scrawl/content.txt`.
- Tauri currently has `csp: null`, and `macOSPrivateApi` is enabled globally.
- Generated Tauri schemas are committed without a documented regeneration
  policy.
- Release metadata is incomplete: authors are empty, versioning is duplicated,
  and there is no signing, updater, packaging, or release workflow.
- The remote default branch is still named `master`; renaming it to `main` is a
  separate repository-administration change.

## Continuation roadmap

### Phase 0 — Make the branch reproducible

Status: completed on 2026-07-29.

1. Unignored and committed `src/main.js`.
2. Validated a source-only checkout with `npm ci`, frontend build, Rust check,
   and a Tauri no-bundle build.
3. Restored a root README and license, including prerequisites and local
   commands.
4. Updated the JavaScript toolchain and lockfile; the full `npm audit` is clean.

Acceptance criteria:

- a clean clone builds without local-only files;
- all documented setup commands work;
- production and development dependency audits have no known vulnerabilities.

### Phase 1 — Protect user data

Status: completed (plus Windows runtime fixes for `indentWithTab`, fold toggle,
auto-indent on Enter, window-level shortcuts, close/quit, fullscreen Escape,
and non-transparent Windows chrome).

1. Introduced typed settings (`AppSettings`) and storage results
   (`ContentLoadResult`, `SettingsLoadResult`, `StorageError`) in
   `src-tauri/src/storage.rs` instead of raw JSON and empty catches.
2. Implemented atomic temp-file + sync + rename writes (with Windows sharing
   retry) for content and settings.
3. Added serialized autosave scheduling and pending-save flush on window close
   and `Cmd/Ctrl+S`.
4. Added persistent, actionable load/save error banners with retry and
   safe read-only fallback when initial content read fails.
5. Added automatic, non-destructive migration from `~/.fromscratch/content.txt`
   on first launch when `~/.scrawl/content.txt` does not exist.
6. Added `--portable`, `--portable <DIR>`, and `--portable=<DIR>` path
   resolution with Rust unit tests.

Acceptance criteria:

- injected read/write failures are visible and recoverable;
- interruption during a write cannot destroy the last valid content;
- existing users can preserve or migrate their scratchpad.

### Phase 2 — Establish tests and CI

1. Extract checkbox, go-to-line, fold-range, and settings logic into testable
   modules.
2. Add frontend unit tests for editor commands and persistence scheduling.
3. Add Rust tests for path resolution, migration, atomic writes, and malformed
   settings.
4. Add an end-to-end smoke test for launch, edit, restart, and content restore.
5. Add CI for formatting, linting, frontend tests/build, Rust formatting,
   Clippy, Rust tests, and a Tauri build on supported platforms.

Acceptance criteria:

- core editor and storage behavior has deterministic automated coverage;
- pull requests cannot merge with a failed build, lint, or test job.

### Phase 3 — Close intentional parity gaps

1. Decide which legacy behaviors remain product requirements.
2. Restore fold state, window state, and single-instance behavior.
3. Implement consistent close/quit and fullscreen shortcuts across platforms.
4. Restore or deliberately replace menus, update UX, vibrancy, and external
   link behavior.
5. Run a manual parity matrix on macOS, Windows, and Linux.

Acceptance criteria:

- every legacy behavior is marked implemented, intentionally changed, or
  intentionally dropped;
- supported platforms pass the agreed parity matrix.

### Phase 4 — Harden and ship

1. Replace `csp: null` with the narrowest working content security policy.
2. Review Tauri capabilities and platform-specific private API usage.
3. Finalize identifiers, authors, icons, versions, and bundle targets.
4. Add signing/notarization and a release workflow.
5. Produce installable artifacts and test upgrade, uninstall, portable mode,
   and data retention.
6. Rename the remote default branch to `main` if desired, update repository
   settings, and retarget the rewrite branch after the administration change.

Acceptance criteria:

- signed artifacts install and launch on every supported platform;
- upgrades preserve content and settings;
- release and rollback procedures are documented and repeatable.

## Recommended next slice

Complete Phase 2 by adding a CI workflow (lint/format, `npm test`, `npm run build`,
`cargo clippy`, `cargo test`, and cross-platform Tauri builds) and an automated
end-to-end smoke test, then proceed to Phase 3 parity items (fold restoration,
window state restoration, single-instance behavior).
