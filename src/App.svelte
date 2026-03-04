<script>
  import { onMount, onDestroy } from 'svelte';
  import {
    EditorView,
    keymap,
    highlightActiveLine,
    highlightActiveLineGutter,
    drawSelection,
    highlightSpecialChars,
    showPanel,
  } from '@codemirror/view';
  import { EditorState, StateField, StateEffect } from '@codemirror/state';
  import {
    history,
    historyKeymap,
    defaultKeymap,
    indentWithTab,
    moveLineUp,
    moveLineDown,
    deleteLine,
    indentLess,
  } from '@codemirror/commands';
  import {
    search,
    openSearchPanel,
    closeSearchPanel,
    replaceAll,
  } from '@codemirror/search';
  import {
    codeFolding,
    foldGutter,
    foldCode,
    foldService,
    indentUnit,
  } from '@codemirror/language';
  import { invoke } from '@tauri-apps/api/core';
  import { scrawlTheme } from './theme.js';
  import Shortcuts from './Shortcuts.svelte';

  const DEFAULT_CONTENT =
    '|> Welcome to Scrawl.\n\n\n' +
    "This app saves everything you type automatically, there's no need to save manually." +
    '\n\nYou can type neat arrows like these: ' +
    '->, -->, ->> and =>, courtesy of the font "Fira Code".\n\n' +
    '\tScrawl also does automatic indenting\n' +
    "\tand more. So delete this text & let's go!";

  let editorEl;
  let view;

  // Reactive state
  let fontSize = $state(1);
  let lightTheme = $state(false);
  let shortcutsVisible = $state(false);
  let mockVisible = $state(false);

  let saveTimer;
  let mockTimer;

  // ── Settings persistence ────────────────────────────────────────────────────

  async function loadSettings() {
    try {
      const s = await invoke('read_settings');
      if (s.fontSize != null) fontSize = s.fontSize;
      if (s.lightTheme != null) lightTheme = s.lightTheme;
    } catch {}
  }

  async function saveSettings() {
    try {
      await invoke('write_settings', { settings: { fontSize, lightTheme } });
    } catch {}
  }

  async function loadContent() {
    try {
      const c = await invoke('read_content');
      return c || DEFAULT_CONTENT;
    } catch {
      return DEFAULT_CONTENT;
    }
  }

  function scheduleContentSave(content) {
    clearTimeout(saveTimer);
    saveTimer = setTimeout(async () => {
      try {
        await invoke('write_content', { content });
      } catch {}
    }, 500);
  }

  // ── UI actions ──────────────────────────────────────────────────────────────

  function showMockMessage() {
    clearTimeout(mockTimer);
    mockVisible = true;
    mockTimer = setTimeout(() => (mockVisible = false), 1000);
  }

  function updateFont(diff, reset = false) {
    fontSize = reset ? 1 : Math.min(Math.max(fontSize + diff, 0.5), 2.5);
    saveSettings();
  }

  function toggleTheme() {
    lightTheme = !lightTheme;
    saveSettings();
  }

  async function toggleFullscreen() {
    try {
      await invoke('toggle_fullscreen');
    } catch {}
  }

  // ── Checkbox support ────────────────────────────────────────────────────────

  function checkboxSupport(editorView) {
    const { state } = editorView;
    const changes = [];

    for (const range of state.selection.ranges) {
      const startLine = state.doc.lineAt(range.from);
      const endLine = state.doc.lineAt(range.to);

      for (let n = startLine.number; n <= endLine.number; n++) {
        const line = state.doc.line(n);
        const text = line.text;
        const trimmed = text.trimStart();
        const pad = text.length - trimmed.length;

        const CHECKED = '[✓] ';
        const UNCHECKED = '[ ] ';

        if (trimmed.trim() === '') {
          // Empty line — append checkbox
          changes.push({ from: line.to, insert: UNCHECKED });
        } else if (trimmed.startsWith(CHECKED)) {
          // Checked → unchecked
          changes.push({ from: line.from + pad, to: line.from + pad + 4, insert: UNCHECKED });
        } else if (trimmed.startsWith(UNCHECKED)) {
          // Unchecked → checked
          changes.push({ from: line.from + pad, to: line.from + pad + 4, insert: CHECKED });
        } else {
          // Add checkbox before text
          changes.push({ from: line.from + pad, insert: UNCHECKED });
        }
      }
    }

    editorView.dispatch(state.update({ changes, userEvent: 'checkbox' }));
    return true;
  }

  // ── Indent-based fold service ───────────────────────────────────────────────

  function indentFoldRange(state, lineStart) {
    const line = state.doc.lineAt(lineStart);
    const text = line.text;
    if (!text.trim()) return null;

    const baseIndent = text.match(/^\s*/)[0].length;
    const totalLines = state.doc.lines;
    let lastTo = line.to;

    for (let n = line.number + 1; n <= totalLines; n++) {
      const next = state.doc.line(n);
      const nextText = next.text;
      if (!nextText.trim()) {
        lastTo = next.to;
        continue;
      }
      const nextIndent = nextText.match(/^\s*/)[0].length;
      if (nextIndent <= baseIndent) break;
      lastTo = next.to;
    }

    return lastTo === line.to ? null : { from: line.to, to: lastTo };
  }

  // ── Custom go-to-line (supports line, line:col, +n, -n) ────────────────────
  // Uses CM6's showPanel API to create an inline panel (no window.prompt)

  function navigateToLine(editorView, text) {
    const t = text.trim();
    if (!t) return;

    const currentLine = editorView.state.doc.lineAt(
      editorView.state.selection.main.head
    ).number;

    let targetLine, col = 1;

    if (t.startsWith('+')) {
      targetLine = currentLine + (parseInt(t.slice(1)) || 0);
    } else if (t.startsWith('-')) {
      targetLine = currentLine - (parseInt(t.slice(1)) || 0);
    } else if (t.includes(':')) {
      const [l, c] = t.split(':');
      targetLine = parseInt(l) || currentLine;
      col = parseInt(c) || 1;
    } else {
      targetLine = parseInt(t) || currentLine;
    }

    const total = editorView.state.doc.lines;
    targetLine = Math.max(1, Math.min(targetLine, total));
    const docLine = editorView.state.doc.line(targetLine);
    const pos = Math.min(docLine.from + col - 1, docLine.to);

    editorView.dispatch({
      selection: { anchor: pos },
      effects: EditorView.scrollIntoView(pos, { y: 'center' }),
      userEvent: 'select',
    });
  }

  // Panel state field for go-to-line
  const gotoLinePanel = StateField.define({
    create: () => false,
    update: (value, tr) => {
      for (const e of tr.effects) {
        if (e.is(openGotoLine)) return true;
        if (e.is(closeGotoLine)) return false;
      }
      return value;
    },
    provide: (f) =>
      showPanel.from(f, (open) =>
        open
          ? (editorView) => {
              const dom = document.createElement('div');
              dom.className = 'cm-gotoLine-panel';
              const input = document.createElement('input');
              input.type = 'text';
              input.placeholder = 'Go to line (line:col, +n, -n)…';
              input.setAttribute('aria-label', 'Go to line');

              input.addEventListener('keydown', (e) => {
                if (e.key === 'Enter') {
                  e.preventDefault();
                  navigateToLine(editorView, input.value);
                  editorView.dispatch({ effects: closeGotoLine.of(null) });
                  editorView.focus();
                } else if (e.key === 'Escape') {
                  editorView.dispatch({ effects: closeGotoLine.of(null) });
                  editorView.focus();
                }
              });

              dom.appendChild(input);
              return {
                dom,
                top: true,
                mount() {
                  input.focus();
                  input.select();
                },
              };
            }
          : null
      ),
  });

  const openGotoLine = StateEffect.define();
  const closeGotoLine = StateEffect.define();

  function customGotoLine(editorView) {
    editorView.dispatch({ effects: openGotoLine.of(null) });
    return true;
  }

  // ── Editor setup ────────────────────────────────────────────────────────────

  onMount(async () => {
    await loadSettings();
    const content = await loadContent();

    const extensions = [
      // History (undo/redo)
      history(),

      // Visual
      drawSelection(),
      highlightActiveLine(),
      highlightActiveLineGutter(),
      highlightSpecialChars(),

      // Indentation
      indentUnit.of('\t'),
      indentWithTab,

      // Line wrapping
      EditorView.lineWrapping,

      // Folding (indent-based)
      codeFolding({ placeholderText: ' … ' }),
      foldGutter(),
      foldService.of(indentFoldRange),

      // Search
      search({ top: true }),

      // Go-to-line panel
      gotoLinePanel,

      // Theme
      scrawlTheme,

      // Keymaps
      keymap.of([
        // Override: search
        { key: 'Mod-f', run: openSearchPanel, preventDefault: true },
        { key: 'Shift-Mod-f', run: openSearchPanel, preventDefault: true },
        { key: 'Shift-Mod-r', run: replaceAll, preventDefault: true },
        { key: 'Escape', run: closeSearchPanel },

        // Go to line
        { key: 'Mod-g', run: customGotoLine, preventDefault: true },

        // Move lines
        { key: 'Mod-ArrowUp', run: moveLineUp },
        { key: 'Mod-ArrowDown', run: moveLineDown },

        // Delete line
        { key: 'Mod-d', run: deleteLine },

        // Folding
        { key: 'Mod-[', run: foldCode },
        { key: 'Mod-]', run: foldCode },
        { key: 'Mod-k', run: foldCode },

        // Checkboxes
        { key: 'Mod-/', run: checkboxSupport, preventDefault: true },
        { key: 'Mod-l', run: checkboxSupport, preventDefault: true },

        // Theme toggle
        { key: 'Mod-i', run: () => { toggleTheme(); return true; }, preventDefault: true },

        // Font size
        { key: 'Mod-=', run: () => { updateFont(0.1); return true; }, preventDefault: true },
        { key: 'Mod-+', run: () => { updateFont(0.1); return true; }, preventDefault: true },
        { key: 'Mod--', run: () => { updateFont(-0.1); return true; }, preventDefault: true },
        { key: 'Mod-0', run: () => { updateFont(0, true); return true; }, preventDefault: true },

        // Autosave mock
        { key: 'Mod-s', run: () => { showMockMessage(); return true; }, preventDefault: true },

        // Shortcuts overlay
        { key: 'F1', run: () => { shortcutsVisible = !shortcutsVisible; return true; } },

        // Fullscreen
        { key: 'F11', run: () => { toggleFullscreen(); return true; } },

        // Indent
        { key: 'Shift-Tab', run: indentLess },

        // History
        ...historyKeymap,

        // Defaults (after our overrides)
        ...defaultKeymap,
      ]),

      // Autosave on every doc change
      EditorView.updateListener.of((update) => {
        if (update.docChanged) {
          scheduleContentSave(update.state.doc.toString());
        }
      }),
    ];

    const state = EditorState.create({ doc: content, extensions });

    view = new EditorView({ state, parent: editorEl });
    view.focus();
  });

  onDestroy(() => {
    view?.destroy();
    clearTimeout(saveTimer);
    clearTimeout(mockTimer);
  });
</script>

<div
  class="scrawl-root"
  style="font-size: {fontSize}rem; {lightTheme
    ? 'filter: invert(100%) hue-rotate(20deg) brightness(1.1) contrast(1.4) grayscale(20%);'
    : ''}"
>
  <!-- macOS title-bar drag region -->
  <div class="titlebar" aria-hidden="true"></div>

  <!-- CodeMirror editor mounts here -->
  <div class="editor-wrap" bind:this={editorEl}></div>

  <!-- "Already saved" toast -->
  <div class="nosave {mockVisible ? 'active' : ''}" aria-live="polite">
    Already saved! ;)
  </div>

  <!-- Shortcuts overlay -->
  <Shortcuts visible={shortcutsVisible} onclose={() => (shortcutsVisible = false)} />
</div>

<style>
  .scrawl-root {
    position: absolute;
    inset: 0;
    transition: 0.4s ease filter;
    background: rgba(0, 43, 54, 1);
  }

  .editor-wrap {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }

  .editor-wrap :global(.cm-editor) {
    height: 100%;
    width: 100%;
    background: transparent;
  }

  /* Top/bottom fade gradient (non-macOS) */
  .editor-wrap::before,
  .editor-wrap::after {
    pointer-events: none;
    position: absolute;
    z-index: 4;
    display: block;
    content: ' ';
    left: 0;
    top: 0;
    width: 100%;
    height: 54px;
    background: linear-gradient(to top, rgba(0, 43, 54, 0), rgba(0, 43, 54, 1) 5%);
  }

  .editor-wrap::after {
    top: auto;
    bottom: 0;
    height: 3rem;
    background: linear-gradient(to bottom, rgba(0, 43, 54, 0), rgba(0, 43, 54, 1) 5%);
  }

  /* Hide scroll overflow on X axis */
  .editor-wrap :global(.cm-scroller) {
    overflow-x: hidden !important;
  }

  /* Ensure active line gutter shows fold marker */
  .editor-wrap :global(.cm-activeLineGutter .cm-gutterElement) {
    opacity: 1 !important;
  }
</style>
