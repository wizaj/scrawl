# Scrawl rewrite continuation plan

## Current state

- Working branch: `main`
- Upstream default branch: `origin/master` (the remote does not currently have a `main` branch)
- Branch position after Phase 0: three commits ahead of `origin/master`, zero
  commits behind
- Stack: Tauri 2, Svelte 5, CodeMirror 6, and Vite 6
- Verification completed on 2026-07-29:
  - `npm run build` passes in the current checkout
  - `cargo check --locked` passes
  - `cargo test --locked` passes with zero tests
  - `npm run tauri -- build --debug --no-bundle` passes
  - `npm audit --omit=dev` reports no production dependency vulnerabilities
  - Full `npm audit` reports no known vulnerabilities after the Phase 0
    dependency refresh

The branch was rebased against the fetched upstream default branch. The rebase
was a no-op because the rewrite already starts at the current `origin/master`
tip.

## Audit findings

### Release blockers

1. There is no automated test coverage or CI workflow for the rewrite.
2. Frontend persistence errors are swallowed, so a failed autosave is invisible
   to the user and risks silent data loss.
3. Content and settings writes are direct replacements rather than atomic
   writes. A crash or interrupted write can corrupt the only scratchpad.

### Parity gaps

The first rewrite commit covers the core editor experience, but it does not yet
match the legacy application completely:

- folded sections are not restored between launches;
- window bounds and maximized state are not restored;
- single-instance behavior is absent;
- `--portable` does not accept a caller-supplied directory and uses different
  storage semantics from the legacy application;
- platform menus, explicit quit shortcuts, fullscreen escape behavior, and
  update messaging are absent;
- macOS vibrancy/background behavior has not been reproduced;
- drag-and-drop prevention and external-link handling have not been verified.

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

1. Introduce typed settings and storage results instead of raw JSON and empty
   catches.
2. Write content and settings atomically with temporary files plus rename.
3. Flush pending content on application/window close.
4. Show a persistent, actionable save-error state and retry safely.
5. Add migration or explicit import for the legacy content location.
6. Define and test normal, portable, and custom portable storage paths.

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

Begin Phase 1 with typed storage errors, atomic writes, pending-save flush, and
visible retry behavior. Complete that data-safety slice before adding further
parity features.
