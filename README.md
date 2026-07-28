# Scrawl

Scrawl is a minimal, autosaving scratchpad. This repository contains a modern
rewrite of [FromScratch](https://github.com/Kilian/fromscratch) using Tauri 2,
Svelte 5, CodeMirror 6, and Vite.

The rewrite is under active development. See [REWRITE_PLAN.md](./REWRITE_PLAN.md)
for the current audit, remaining parity work, and release roadmap. The original
Electron application remains available under [`legacy/`](./legacy/).

## Features

- one continuously autosaved plain-text scratchpad;
- automatic indentation and indent-based folding;
- keyboard-driven line movement, deletion, search, replace, and navigation;
- todo checkboxes with `[ ]` and `[✓]`;
- light and dark themes;
- adjustable editor text size;
- Fira Code ligatures;
- fullscreen and a built-in shortcut reference;
- portable storage next to the executable.

## Prerequisites

- Node.js 20.19 or newer;
- npm;
- a current stable Rust toolchain;
- the [Tauri 2 platform prerequisites](https://v2.tauri.app/start/prerequisites/)
  for your operating system.

The Phase 0 baseline was verified with Node.js 26 and Rust 1.93.

## Development

Install the locked JavaScript dependencies:

```sh
npm ci
```

Run the desktop application in development mode:

```sh
npm run tauri dev
```

Build the frontend:

```sh
npm run build
```

Check the Rust backend and build an unpackaged debug application:

```sh
cargo check --locked --manifest-path src-tauri/Cargo.toml
npm run tauri -- build --debug --no-bundle
```

## Data

In normal mode, content is stored at `~/.scrawl/content.txt` and settings at
`~/.scrawl/settings.json`.

Passing `--portable` stores both files in a `scrawl-data` directory next to the
executable:

```sh
scrawl --portable
```

Custom portable directories and automatic migration from the legacy
`~/.fromscratch/content.txt` location are planned but not implemented yet.
Back up existing content before testing the rewrite with important data.

## Keyboard shortcuts

Press `F1` inside Scrawl for the complete shortcut list. Common shortcuts use
`Cmd` on macOS and `Ctrl` on Windows and Linux:

| Shortcut | Action |
| --- | --- |
| `Cmd/Ctrl+S` | Show the autosave confirmation |
| `Cmd/Ctrl+F` | Search |
| `Shift+Cmd/Ctrl+F` | Replace |
| `Cmd/Ctrl+G` | Go to a line |
| `Cmd/Ctrl+/` or `Cmd/Ctrl+L` | Add or toggle a checkbox |
| `Cmd/Ctrl+Up/Down` | Move the current line |
| `Cmd/Ctrl+D` | Delete the current line |
| `Cmd/Ctrl+I` | Toggle the theme |
| `Cmd/Ctrl+=/-/0` | Adjust or reset text size |
| `Cmd/Ctrl+[/]/K` | Fold a block |
| `F11` | Toggle fullscreen |

## License

[MIT](./LICENSE)
