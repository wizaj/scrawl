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
  import { EditorState, StateField, StateEffect, Compartment } from '@codemirror/state';
  import {
    history,
    historyKeymap,
    defaultKeymap,
    indentWithTab,
    insertNewlineKeepIndent,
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
    searchPanelOpen,
  } from '@codemirror/search';
  import {
    codeFolding,
    foldGutter,
    toggleFold,
    foldService,
    indentUnit,
  } from '@codemirror/language';
  import { invoke } from '@tauri-apps/api/core';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { scrawlTheme } from './theme.js';
  import Shortcuts from './Shortcuts.svelte';
  import {
    DEFAULT_CONTENT,
    checkboxSupport,
    indentFoldRange,
    navigateToLine,
  } from './lib/editorCommands.js';
  import { createSaveController, formatStorageError } from './lib/persistence.js';

  const isMac = navigator.platform.includes('Mac');
  const editableCompartment = new Compartment();

  let editorEl;
  let view;
  let appWindow;
  let unlistenClose = null;
  let isForceClosing = false;
  let suppressAutosave = false;

  // Reactive state
  let fontSize = $state(1);
  let lightTheme = $state(false);
  let shortcutsVisible = $state(false);
  let toastMessage = $state('Already saved! ;)');
  let toastVisible = $state(false);

  // Persistence status
  let loadError = $state(null);
  let saveError = $state(null);
  let saveStatus = $state('idle');
  let settingsNotice = $state(null);
  let closeBlockedBySaveError = $state(false);

  let toastTimer;

  const saveController = createSaveController({
    write: (content) => invoke('write_content', { content }),
    debounceMs: 500,
    onStateChange: (next) => {
      saveStatus = next.status;
      saveError = next.error;
      if (next.status === 'saved' || next.status === 'idle') {
        closeBlockedBySaveError = false;
      }
    },
  });

  // ── Toast helper ────────────────────────────────────────────────────────────

  function showToast(message, durationMs = 1200) {
    clearTimeout(toastTimer);
    toastMessage = message;
    toastVisible = true;
    toastTimer = setTimeout(() => {
      toastVisible = false;
    }, durationMs);
  }

  // ── Settings & Content persistence ──────────────────────────────────────────

  async function syncWindowTheme(nextLightTheme) {
    try {
      await invoke('set_window_theme', { lightTheme: nextLightTheme });
    } catch {}
  }

  async function loadSettings() {
    try {
      const result = await invoke('read_settings');
      if (result?.settings) {
        if (typeof result.settings.fontSize === 'number') {
          fontSize = result.settings.fontSize;
        }
        if (typeof result.settings.lightTheme === 'boolean') {
          lightTheme = result.settings.lightTheme;
        }
      }
      settingsNotice = result?.warning ?? null;
      void syncWindowTheme(lightTheme);
    } catch (err) {
      settingsNotice = `Could not load settings: ${formatStorageError(err)}`;
    }
  }

  async function saveSettings() {
    try {
      const saved = await invoke('write_settings', {
        settings: { fontSize, lightTheme },
      });
      if (saved && typeof saved.fontSize === 'number') {
        fontSize = saved.fontSize;
      }
      settingsNotice = null;
    } catch (err) {
      settingsNotice = `Could not save settings: ${formatStorageError(err)}`;
    }
  }

  async function loadInitialContent() {
    try {
      const result = await invoke('read_content');
      loadError = null;
      const docContent = result.content !== null ? result.content : DEFAULT_CONTENT;
      saveController.seed(docContent);

      if (result.migratedFromLegacy) {
        showToast('Imported notes from ~/.fromscratch', 2800);
      }

      return { ok: true, content: docContent };
    } catch (err) {
      loadError = formatStorageError(err);
      return { ok: false, content: '' };
    }
  }

  async function retryLoad() {
    const res = await loadInitialContent();
    if (res.ok && view) {
      suppressAutosave = true;
      try {
        view.dispatch({
          changes: { from: 0, to: view.state.doc.length, insert: res.content },
          effects: editableCompartment.reconfigure(EditorView.editable.of(true)),
        });
      } finally {
        suppressAutosave = false;
      }
      view.focus();
      showToast('Loaded notes!');
    }
  }

  async function handleManualSave() {
    if (loadError) {
      await retryLoad();
      return;
    }

    if (saveController.hasUnsavedChanges()) {
      const res = await saveController.flush();
      if (res.ok) {
        showToast('Saved!');
      }
      return;
    }

    showToast('Already saved! ;)');
  }

  async function retrySave() {
    const res = await saveController.retry();
    if (res.ok) {
      showToast('Saved!');
      view?.focus();
    }
  }

  async function forceCloseWindow() {
    isForceClosing = true;
    saveController.dispose();
    try {
      await appWindow?.destroy();
    } catch {
      window.close();
    }
  }

  async function requestWindowClose() {
    try {
      await appWindow?.close();
    } catch {
      window.close();
    }
  }

  // ── UI actions ──────────────────────────────────────────────────────────────

  function updateFont(diff, reset = false) {
    const next = reset ? 1 : Math.min(Math.max(Number((fontSize + diff).toFixed(2)), 0.5), 2.5);
    fontSize = next;
    void saveSettings();
  }

  function toggleTheme() {
    lightTheme = !lightTheme;
    void syncWindowTheme(lightTheme);
    void saveSettings();
  }

  async function toggleFullscreen() {
    try {
      await invoke('toggle_fullscreen');
    } catch {}
  }

  async function exitFullscreen() {
    try {
      await invoke('exit_fullscreen');
    } catch {}
  }

  function toggleShortcutsOverlay() {
    shortcutsVisible = !shortcutsVisible;
    if (!shortcutsVisible) {
      view?.focus();
    }
  }

  // ── Custom go-to-line (supports line, line:col, +n, -n) ────────────────────

  const openGotoLine = StateEffect.define();
  const closeGotoLine = StateEffect.define();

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
                  e.preventDefault();
                  e.stopPropagation();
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

  function customGotoLine(editorView) {
    editorView.dispatch({ effects: openGotoLine.of(null) });
    return true;
  }

  // ── Global keyboard & drag-drop handlers ───────────────────────────────────

  function handleWindowKeydown(e) {
    const mod = isMac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;
    const key = e.key.toLowerCase();

    if (e.key === 'F1') {
      e.preventDefault();
      toggleShortcutsOverlay();
      return;
    }

    if (e.key === 'F11') {
      e.preventDefault();
      void toggleFullscreen();
      return;
    }

    if (e.key === 'Escape') {
      if (shortcutsVisible) {
        e.preventDefault();
        shortcutsVisible = false;
        view?.focus();
        return;
      }
      if (view?.state.field(gotoLinePanel)) {
        e.preventDefault();
        view.dispatch({ effects: closeGotoLine.of(null) });
        view.focus();
        return;
      }
      if (view && searchPanelOpen(view.state)) {
        e.preventDefault();
        closeSearchPanel(view);
        view.focus();
        return;
      }
      void exitFullscreen();
      return;
    }

    // Block accidental browser/webview reloads (keep Shift+Mod+R for Replace All)
    if (e.key === 'F5' || (mod && !e.shiftKey && !e.altKey && key === 'r')) {
      e.preventDefault();
      return;
    }

    if (!mod || e.altKey) return;

    if (!e.shiftKey && key === 's') {
      e.preventDefault();
      void handleManualSave();
    } else if (!e.shiftKey && key === 'i') {
      e.preventDefault();
      toggleTheme();
    } else if (e.key === '=' || e.key === '+') {
      e.preventDefault();
      updateFont(0.1);
    } else if (e.key === '-' || e.key === '_') {
      e.preventDefault();
      updateFont(-0.1);
    } else if (!e.shiftKey && e.key === '0') {
      e.preventDefault();
      updateFont(0, true);
    } else if (!e.shiftKey && (key === 'w' || key === 'q')) {
      e.preventDefault();
      void requestWindowClose();
    }
  }

  function handleDragEvent(e) {
    if (e.dataTransfer?.types?.includes('Files')) {
      e.preventDefault();
    }
  }

  // ── Editor setup ────────────────────────────────────────────────────────────

  onMount(async () => {
    if (isMac) {
      document.documentElement.classList.add('platform-darwin');
    }
    window.addEventListener('keydown', handleWindowKeydown, true);
    window.addEventListener('dragover', handleDragEvent);
    window.addEventListener('drop', handleDragEvent);

    try {
      appWindow = getCurrentWindow();
      unlistenClose = await appWindow.onCloseRequested(async (event) => {
        if (isForceClosing) return;
        if (saveController.hasUnsavedChanges()) {
          event.preventDefault();
          const res = await saveController.flush();
          if (res.ok) {
            isForceClosing = true;
            await appWindow.destroy();
          } else {
            closeBlockedBySaveError = true;
          }
        }
      });
    } catch {
      // Running in plain browser preview outside Tauri runtime
    }

    await loadSettings();
    const loaded = await loadInitialContent();

    const extensions = [
      // History (undo/redo)
      history(),

      // Editable state (locked read-only if initial file read failed)
      editableCompartment.of(EditorView.editable.of(loaded.ok)),

      // Visual
      drawSelection(),
      highlightActiveLine(),
      highlightActiveLineGutter(),
      highlightSpecialChars(),

      // Indentation
      indentUnit.of('\t'),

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

      // Keymaps (order matters: custom overrides before defaults)
      keymap.of([
        // Auto-indent on Enter for plain-text notes
        { key: 'Enter', run: insertNewlineKeepIndent },

        // Tab indentation (KeyBinding must live inside keymap.of)
        indentWithTab,
        { key: 'Shift-Tab', run: indentLess },

        // Search & replace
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

        // Folding (toggle fold/unfold)
        { key: 'Mod-[', run: toggleFold, preventDefault: true },
        { key: 'Mod-]', run: toggleFold, preventDefault: true },
        { key: 'Mod-k', run: toggleFold, preventDefault: true },

        // Checkboxes
        { key: 'Mod-/', run: checkboxSupport, preventDefault: true },
        { key: 'Mod-l', run: checkboxSupport, preventDefault: true },

        // History
        ...historyKeymap,

        // Defaults (after our overrides)
        ...defaultKeymap,
      ]),

      // Autosave on every user doc change (never overwrite if initial load failed)
      EditorView.updateListener.of((update) => {
        if (update.docChanged && !loadError && !suppressAutosave) {
          saveController.schedule(update.state.doc.toString());
        }
      }),
    ];

    const state = EditorState.create({ doc: loaded.content, extensions });

    view = new EditorView({ state, parent: editorEl });
    if (loaded.ok) {
      view.focus();
    }
  });

  onDestroy(() => {
    document.documentElement.classList.remove('platform-darwin');
    window.removeEventListener('keydown', handleWindowKeydown, true);
    window.removeEventListener('dragover', handleDragEvent);
    window.removeEventListener('drop', handleDragEvent);
    unlistenClose?.();
    view?.destroy();
    saveController.dispose();
    clearTimeout(toastTimer);
  });
</script>

<div
  class="scrawl-root"
  style="font-size: {fontSize}rem; {lightTheme
    ? 'filter: invert(100%) hue-rotate(20deg) brightness(1.1) contrast(1.4) grayscale(20%);'
    : ''}"
>
  {#if isMac}
    <!-- macOS title-bar drag region -->
    <div class="titlebar" data-tauri-drag-region aria-hidden="true"></div>
  {/if}

  <!-- CodeMirror editor mounts here -->
  <div class="editor-wrap" bind:this={editorEl}></div>

  <!-- Toast feedback -->
  <div class="nosave {toastVisible ? 'active' : ''}" aria-live="polite">
    {toastMessage}
  </div>

  <!-- Actionable storage error / warning banner -->
  {#if loadError}
    <div class="status-banner error" role="alert">
      <span class="status-text">Could not load scratchpad: {loadError}</span>
      <div class="status-actions">
        <button type="button" onclick={retryLoad}>Retry</button>
      </div>
    </div>
  {:else if saveError}
    <div class="status-banner error" role="alert">
      <span class="status-text">
        {closeBlockedBySaveError
          ? `Unsaved changes could not be saved before closing: ${saveError}`
          : `Autosave failed: ${saveError}`}
      </span>
      <div class="status-actions">
        <button type="button" onclick={retrySave} disabled={saveStatus === 'saving'}>
          {saveStatus === 'saving' ? 'Retrying…' : 'Retry save'}
        </button>
        {#if closeBlockedBySaveError}
          <button type="button" class="danger" onclick={forceCloseWindow}>
            Close without saving
          </button>
        {/if}
      </div>
    </div>
  {:else if settingsNotice}
    <div class="status-banner warning" role="status">
      <span class="status-text">{settingsNotice}</span>
      <div class="status-actions">
        <button type="button" onclick={() => (settingsNotice = null)}>Dismiss</button>
      </div>
    </div>
  {/if}

  <!-- Shortcuts overlay -->
  <Shortcuts
    visible={shortcutsVisible}
    onclose={() => {
      shortcutsVisible = false;
      view?.focus();
    }}
  />
</div>

<style>
  .scrawl-root {
    position: absolute;
    inset: 0;
    transition: 0.4s ease filter;
    background: rgba(0, 43, 54, 1);
  }

  :global(.platform-darwin) .scrawl-root {
    background: rgba(0, 43, 54, 0.35);
  }

  :global(.platform-darwin) .editor-wrap::before,
  :global(.platform-darwin) .editor-wrap::after {
    display: none;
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
    height: 36px;
    background: linear-gradient(to top, rgba(0, 43, 54, 0), rgba(0, 43, 54, 1) 15%);
  }

  .editor-wrap::after {
    top: auto;
    bottom: 0;
    height: 3rem;
    background: linear-gradient(to bottom, rgba(0, 43, 54, 0), rgba(0, 43, 54, 1) 15%);
  }

  /* Hide scroll overflow on X axis */
  .editor-wrap :global(.cm-scroller) {
    overflow-x: hidden !important;
  }

  /* Ensure active line gutter shows fold marker */
  .editor-wrap :global(.cm-activeLineGutter .cm-gutterElement) {
    opacity: 1 !important;
  }

  .status-banner {
    position: fixed;
    left: 1rem;
    right: 1rem;
    bottom: 0.75rem;
    z-index: 40;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.6rem 0.9rem;
    border-radius: 0.4rem;
    font-size: 0.85rem;
    line-height: 1.35;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
  }

  .status-banner.error {
    background: #5b1f22;
    color: #ffd7d7;
    border: 1px solid rgba(255, 130, 130, 0.45);
  }

  .status-banner.warning {
    background: #473a17;
    color: #f8e7b5;
    border: 1px solid rgba(248, 210, 110, 0.4);
  }

  .status-text {
    flex: 1;
    word-break: break-word;
  }

  .status-actions {
    display: flex;
    gap: 0.5rem;
    flex-shrink: 0;
  }

  .status-actions button {
    font-family: inherit;
    font-size: 0.8rem;
    padding: 0.3rem 0.65rem;
    border-radius: 0.25rem;
    border: 1px solid rgba(255, 255, 255, 0.3);
    background: rgba(255, 255, 255, 0.12);
    color: inherit;
    cursor: pointer;
  }

  .status-actions button:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.22);
  }

  .status-actions button.danger {
    border-color: rgba(255, 160, 160, 0.5);
    background: rgba(0, 0, 0, 0.25);
  }
</style>
