import { EditorView } from '@codemirror/view';

const BG = '#002b36';
const TEXT = '#829696';
// computed lighten/darken approximations in HSL(192, 100%, %)
const BG_L1 = '#012f3d';   // lighten 1%
const BG_L3 = '#033749';   // lighten 3%
const BG_L4 = '#043b4e';   // lighten 4%
const BG_L8 = '#064a61';   // lighten 8%
const BG_L20 = '#0f7b9c';  // lighten 20%

export const scrawlTheme = EditorView.theme(
  {
    '&': {
      color: TEXT,
      backgroundColor: 'transparent',
      height: '100%',
      fontFamily: '"FiraCode-Retina", "FiraCode", monospace',
      fontSize: 'inherit',
      lineHeight: 'inherit',
    },

    '&.cm-focused': {
      outline: 'none',
    },

    '.cm-scroller': {
      overflow: 'auto',
      fontFamily: 'inherit',
      lineHeight: 'inherit',
      paddingTop: '3rem',
      paddingBottom: '4rem',
    },

    '.cm-content': {
      paddingLeft: '5vw',
      paddingRight: '5vw',
      caretColor: TEXT,
    },

    '.cm-line': {
      paddingLeft: '0',
      paddingRight: '0',
    },

    // Font ligatures
    '.cm-content pre, .cm-line': {
      fontVariantLigatures: 'contextual',
    },

    '.cm-cursor, .cm-dropCursor': {
      borderLeftColor: TEXT,
    },

    '&.cm-focused .cm-selectionBackground, .cm-selectionBackground, ::selection': {
      backgroundColor: BG_L3,
    },

    '.cm-activeLine': {
      background: `linear-gradient(90deg, ${BG} 0%, ${BG_L1} 4%, ${BG_L1} 60%, ${BG} 100%)`,
    },

    '.cm-activeLineGutter': {
      backgroundColor: 'transparent',
    },

    // Gutters
    '.cm-gutters': {
      backgroundColor: 'transparent',
      border: 'none',
      color: BG_L20,
      minWidth: '3vw',
    },

    '.cm-gutterElement': {
      paddingLeft: '0',
      paddingRight: '0.3em',
    },

    // Fold gutter
    '.cm-foldGutter .cm-gutterElement': {
      opacity: '0',
      transition: '0.3s ease opacity',
      cursor: 'pointer',
      fontSize: '0.75em',
      lineHeight: '1.8',
    },

    '.cm-foldGutter .cm-gutterElement:hover': {
      opacity: '1',
    },

    // Show fold marker on active line
    '.cm-activeLineGutter.cm-foldGutter, .cm-activeLineGutter .cm-gutterElement': {
      opacity: '1',
    },

    // Fold placeholder " … "
    '.cm-foldPlaceholder': {
      backgroundColor: BG_L3,
      border: 'none',
      color: BG_L20,
      borderRadius: '0.25em',
      padding: '0 0.25em',
    },

    // Search panel
    '.cm-panels': {
      backgroundColor: 'rgb(25, 64, 74)',
      color: 'rgba(255, 255, 255, 0.4)',
      borderTop: 'none',
      borderBottom: 'none',
    },

    '.cm-panels.cm-panels-top': {
      paddingLeft: 'calc(11px + 5vw)',
      paddingRight: 'calc(11px + 5vw)',
    },

    '.cm-search': {
      display: 'flex',
      flexWrap: 'wrap',
      alignItems: 'center',
      gap: '0.5rem',
      padding: '0.5rem 0',
    },

    '.cm-search input': {
      backgroundColor: 'transparent',
      color: 'rgba(255, 255, 255, 0.6)',
      border: 'none',
      outline: 'none',
      fontFamily: 'inherit',
      fontSize: 'inherit',
      borderBottom: '1px solid rgba(255,255,255,0.2)',
    },

    '.cm-search input:focus': {
      borderBottomColor: 'rgba(255,255,255,0.5)',
    },

    '.cm-search label': {
      color: 'rgba(255, 255, 255, 0.4)',
      fontSize: '0.85em',
    },

    '.cm-search button': {
      backgroundColor: 'transparent',
      color: 'rgba(255, 255, 255, 0.4)',
      border: 'none',
      cursor: 'pointer',
      fontFamily: 'inherit',
      fontSize: 'inherit',
      padding: '0 5px',
    },

    '.cm-search button:hover': {
      color: 'rgba(255, 255, 255, 0.7)',
    },

    '.cm-search button[name="close"]': {
      position: 'absolute',
      right: '5vw',
    },

    // Search match highlighting
    '.cm-searchMatch': {
      backgroundColor: BG_L4,
      outline: `2px solid ${BG_L4}`,
      color: BG_L20,
    },

    '.cm-searchMatch.cm-searchMatch-selected': {
      backgroundColor: BG_L8,
    },

    // Custom go-to-line panel
    '.cm-gotoLine-panel': {
      padding: '0.5rem calc(11px + 5vw)',
    },

    '.cm-gotoLine-panel input': {
      backgroundColor: 'transparent',
      color: 'rgba(255, 255, 255, 0.6)',
      border: 'none',
      borderBottom: '1px solid rgba(255,255,255,0.2)',
      outline: 'none',
      fontFamily: 'inherit',
      fontSize: 'inherit',
      width: '18rem',
    },

    '.cm-gotoLine-panel input:focus': {
      borderBottomColor: 'rgba(255,255,255,0.5)',
    },

    // Tooltip
    '.cm-tooltip': {
      backgroundColor: BG_L4,
      color: TEXT,
      border: 'none',
    },
  },
  { dark: true }
);
