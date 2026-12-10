import { EditorView } from '@codemirror/view';

export const DEFAULT_CONTENT =
  '|> Welcome to Scrawl.\n\n\n' +
  "This app saves everything you type automatically, there's no need to save manually." +
  '\n\nYou can type neat arrows like these: ' +
  '->, -->, ->> and =>, courtesy of the font "Fira Code".\n\n' +
  '\tScrawl also does automatic indenting\n' +
  "\tand more. So delete this text & let's go!";

export const CHECKED = '[✓] ';
export const UNCHECKED = '[ ] ';

/**
 * Compute CodeMirror change specs to add or toggle todo checkboxes across all selected lines.
 * Deduplicates line numbers so multiple cursors on the same line never emit overlapping changes.
 */
export function computeCheckboxChanges(state) {
  const seenLines = new Set();
  const changes = [];

  for (const range of state.selection.ranges) {
    const startLine = state.doc.lineAt(range.from);
    const endLine = state.doc.lineAt(range.to);

    for (let n = startLine.number; n <= endLine.number; n++) {
      if (seenLines.has(n)) continue;
      seenLines.add(n);

      const line = state.doc.line(n);
      const text = line.text;
      const trimmed = text.trimStart();
      const pad = text.length - trimmed.length;

      if (trimmed.trim() === '') {
        changes.push({ from: line.to, insert: UNCHECKED });
      } else if (trimmed.startsWith(CHECKED)) {
        changes.push({
          from: line.from + pad,
          to: line.from + pad + CHECKED.length,
          insert: UNCHECKED,
        });
      } else if (trimmed.startsWith(UNCHECKED)) {
        changes.push({
          from: line.from + pad,
          to: line.from + pad + UNCHECKED.length,
          insert: CHECKED,
        });
      } else {
        changes.push({ from: line.from + pad, insert: UNCHECKED });
      }
    }
  }

  return changes;
}

export function checkboxSupport(editorView) {
  const changes = computeCheckboxChanges(editorView.state);
  if (changes.length === 0) return false;
  editorView.dispatch(editorView.state.update({ changes, userEvent: 'checkbox' }));
  return true;
}

/**
 * Indent-based fold service for plain text notes.
 * Stops before trailing blank lines so blank separators remain visible when folded.
 */
export function indentFoldRange(state, lineStart) {
  const line = state.doc.lineAt(lineStart);
  const text = line.text;
  if (!text.trim()) return null;

  const baseIndent = text.match(/^\s*/)[0].length;
  const totalLines = state.doc.lines;
  let lastNonBlankTo = line.to;

  for (let n = line.number + 1; n <= totalLines; n++) {
    const next = state.doc.line(n);
    const nextText = next.text;
    if (!nextText.trim()) {
      continue;
    }
    const nextIndent = nextText.match(/^\s*/)[0].length;
    if (nextIndent <= baseIndent) break;
    lastNonBlankTo = next.to;
  }

  return lastNonBlankTo === line.to ? null : { from: line.to, to: lastNonBlankTo };
}

/**
 * Parse go-to-line input supporting: `42`, `42:10`, `+5`, `-3`.
 */
export function parseGotoLineTarget(text, currentLine, totalLines) {
  const t = text.trim();
  if (!t) return null;

  let targetLine = currentLine;
  let col = 1;

  if (t.startsWith('+')) {
    const delta = Number.parseInt(t.slice(1), 10);
    if (Number.isNaN(delta)) return null;
    targetLine = currentLine + delta;
  } else if (t.startsWith('-')) {
    const delta = Number.parseInt(t.slice(1), 10);
    if (Number.isNaN(delta)) return null;
    targetLine = currentLine - delta;
  } else if (t.includes(':')) {
    const [rawLine, rawCol] = t.split(':');
    const parsedLine = Number.parseInt(rawLine, 10);
    const parsedCol = Number.parseInt(rawCol, 10);
    if (Number.isNaN(parsedLine) && Number.isNaN(parsedCol)) return null;
    targetLine = Number.isNaN(parsedLine) ? currentLine : parsedLine;
    col = Number.isNaN(parsedCol) ? 1 : parsedCol;
  } else {
    const parsedLine = Number.parseInt(t, 10);
    if (Number.isNaN(parsedLine)) return null;
    targetLine = parsedLine;
  }

  const clampedLine = Math.max(1, Math.min(targetLine, Math.max(1, totalLines)));
  const clampedCol = Math.max(1, col);
  return { line: clampedLine, col: clampedCol };
}

export function navigateToLine(editorView, text) {
  const currentLine = editorView.state.doc.lineAt(
    editorView.state.selection.main.head
  ).number;
  const target = parseGotoLineTarget(text, currentLine, editorView.state.doc.lines);
  if (!target) return false;

  const docLine = editorView.state.doc.line(target.line);
  const pos = Math.min(docLine.from + target.col - 1, docLine.to);

  editorView.dispatch({
    selection: { anchor: pos },
    effects: EditorView.scrollIntoView(pos, { y: 'center' }),
    userEvent: 'select',
  });
  return true;
}
