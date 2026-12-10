import test from 'node:test';
import assert from 'node:assert/strict';
import { EditorState, EditorSelection } from '@codemirror/state';
import { keymap } from '@codemirror/view';
import {
  history,
  historyKeymap,
  defaultKeymap,
  indentWithTab,
  insertNewlineKeepIndent,
} from '@codemirror/commands';
import { codeFolding, foldService, indentUnit } from '@codemirror/language';
import {
  CHECKED,
  UNCHECKED,
  computeCheckboxChanges,
  indentFoldRange,
  parseGotoLineTarget,
} from '../src/lib/editorCommands.js';

function applyCheckbox(doc, ranges) {
  const selection = EditorSelection.create(
    ranges.map(([anchor, head = anchor]) => EditorSelection.range(anchor, head))
  );
  const state = EditorState.create({ doc, selection, extensions: [EditorState.allowMultipleSelections.of(true)] });
  const changes = computeCheckboxChanges(state);
  return state.update({ changes }).state.doc.toString();
}

test('EditorState builds cleanly with indentWithTab inside keymap.of', () => {
  const state = EditorState.create({
    doc: '\thello',
    extensions: [
      history(),
      indentUnit.of('\t'),
      codeFolding(),
      foldService.of(indentFoldRange),
      keymap.of([
        { key: 'Enter', run: insertNewlineKeepIndent },
        indentWithTab,
        ...historyKeymap,
        ...defaultKeymap,
      ]),
    ],
  });
  assert.equal(state.doc.toString(), '\thello');
});

test('checkboxSupport adds, toggles, and deduplicates multi-cursor selections on the same line', () => {
  assert.equal(applyCheckbox('buy milk', [[0]]), `${UNCHECKED}buy milk`);
  assert.equal(applyCheckbox(`\t${UNCHECKED}buy milk`, [[2]]), `\t${CHECKED}buy milk`);
  assert.equal(applyCheckbox(`\t${CHECKED}buy milk`, [[2]]), `\t${UNCHECKED}buy milk`);
  assert.equal(applyCheckbox('   ', [[3]]), `   ${UNCHECKED}`);

  // Two cursors on the same line must not produce duplicate changes
  assert.equal(applyCheckbox('same line', [[0], [5]]), `${UNCHECKED}same line`);

  // Multi-line selection toggles each line once
  assert.equal(
    applyCheckbox('one\n[ ] two\n[✓] three', [[0, 20]]),
    `${UNCHECKED}one\n${CHECKED}two\n${UNCHECKED}three`
  );
});

test('indentFoldRange folds indented children and preserves trailing blank lines', () => {
  const doc = [
    'Section A',
    '\tItem 1',
    '\t\tSubitem',
    '',
    'Section B',
  ].join('\n');
  const state = EditorState.create({ doc });
  const line1 = state.doc.line(1);
  const line3 = state.doc.line(3);

  assert.deepEqual(indentFoldRange(state, line1.from), {
    from: line1.to,
    to: line3.to,
  });

  // Leaf line is not foldable
  assert.equal(indentFoldRange(state, line3.from), null);
});

test('parseGotoLineTarget handles absolute, line:col, relative +/-, clamping, and invalid input', () => {
  assert.deepEqual(parseGotoLineTarget('5', 2, 10), { line: 5, col: 1 });
  assert.deepEqual(parseGotoLineTarget('5:12', 2, 10), { line: 5, col: 12 });
  assert.deepEqual(parseGotoLineTarget('+3', 4, 10), { line: 7, col: 1 });
  assert.deepEqual(parseGotoLineTarget('-10', 4, 10), { line: 1, col: 1 });
  assert.deepEqual(parseGotoLineTarget('999', 4, 10), { line: 10, col: 1 });
  assert.equal(parseGotoLineTarget('', 4, 10), null);
  assert.equal(parseGotoLineTarget('abc', 4, 10), null);
});
