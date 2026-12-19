import type { Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import {
  error,
  FONTS,
  onPrimaryContainer,
  onSurface,
  onSurfaceVariant,
  outlineVariant,
  primary,
  primaryContainer,
  surface,
  tertiaryContainer,
} from "./colors";
import type { Config } from "./config";

type Spec = Parameters<typeof EditorView.theme>[0];

const SELECTION =
  "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection";

const layout: Spec = {
  "&": {
    "--wa-editor-gutter": "clamp(16px, 5vw, 40px)",
    height: "100%",
    color: onSurface,
    backgroundColor: surface,
    fontSize: "var(--wa-editor-size, 19px)",
  },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "var(--wa-editor-font)", lineHeight: "1.65", overflowX: "hidden" },
  ".cm-content": {
    boxSizing: "border-box",
    maxWidth: "calc(65ch + 2 * var(--wa-editor-gutter))",
    margin: "0 auto",
    padding: "clamp(16px, 5vh, 48px) var(--wa-editor-gutter)",
    caretColor: primary,
  },
  ".cm-line": { padding: "0" },
  ".cm-placeholder": { color: onSurfaceVariant, fontStyle: "italic" },
  [SELECTION]: { backgroundColor: primaryContainer, color: onPrimaryContainer },
  "&.cm-wa-typewriter .cm-content": { paddingBottom: "50vh" },
  "&.cm-wa-focus .cm-line": { opacity: "0.38" },
  "&.cm-wa-focus .cm-line.cm-wa-current": { opacity: "1" },
};

const marks: Spec = {
  ".cm-wa-tk": {
    backgroundColor: tertiaryContainer,
    color: onSurface,
    borderRadius: "0.3em",
    padding: "0 0.15em",
    fontWeight: "700",
  },
  ".cm-wa-comment": { color: onSurfaceVariant, fontStyle: "italic" },
  ".cm-wa-hr-line": { textAlign: "center", color: onSurfaceVariant },
  ".cm-wa-hr": {
    display: "inline-block",
    width: "100%",
    height: "0",
    verticalAlign: "middle",
    borderTop: `1px solid ${outlineVariant}`,
  },
  ".cm-wa-link": { color: primary },
  ".cm-wa-pill": {
    position: "relative",
    display: "inline-block",
    maxWidth: "100%",
    lineHeight: "1.3",
    padding: "0.1em 0.55em",
    margin: "0 0.1em",
    borderRadius: "1em",
    backgroundColor: primaryContainer,
    color: onPrimaryContainer,
    cursor: "pointer",
    WebkitTapHighlightColor: "transparent",
  },
  ".cm-wa-pill::after": { content: '""', position: "absolute", inset: "-0.45em -0.2em" },
  ".cm-wa-pill:active": { outline: `2px solid ${primary}` },
  ".cm-wa-pill.cm-wa-missing": {
    backgroundColor: "transparent",
    color: error,
    boxShadow: `inset 0 0 0 1px ${error}`,
  },
};

const tooltips: Spec = {
  ".cm-tooltip": {
    backgroundColor: surface,
    color: onSurface,
    border: `1px solid ${outlineVariant}`,
    borderRadius: "12px",
    overflow: "hidden",
    boxShadow: `0 6px 24px color-mix(in srgb, ${onSurface} 18%, transparent)`,
  },
  ".cm-wa-linkmenu": {
    position: "absolute",
    zIndex: "300",
    minWidth: "11rem",
    padding: "6px 0",
    backgroundColor: surface,
    border: `1px solid ${outlineVariant}`,
    borderRadius: "12px",
    boxShadow: `0 6px 24px color-mix(in srgb, ${onSurface} 18%, transparent)`,
    fontFamily: FONTS.sans,
    fontSize: "15px",
  },
  ".cm-wa-linkmenu-item": {
    display: "block",
    width: "100%",
    minHeight: "44px",
    padding: "0 16px",
    border: "none",
    backgroundColor: "transparent",
    color: onSurface,
    font: "inherit",
    textAlign: "start",
    cursor: "pointer",
  },
  ".cm-wa-linkmenu-item:hover, .cm-wa-linkmenu-item:focus-visible": {
    backgroundColor: primaryContainer,
    color: onPrimaryContainer,
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul": {
    fontFamily: FONTS.sans,
    maxHeight: "min(45vh, 20em)",
    minWidth: "min(18em, 85vw)",
    maxWidth: "min(32em, 92vw)",
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li": {
    display: "flex",
    alignItems: "center",
    gap: "0.75em",
    boxSizing: "border-box",
    minHeight: "44px",
    padding: "0.5em 1em",
    lineHeight: "1.3",
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li[aria-selected]": {
    backgroundColor: primaryContainer,
    color: onPrimaryContainer,
  },
  ".cm-completionLabel": { overflow: "hidden", textOverflow: "ellipsis" },
  ".cm-completionMatchedText": { textDecoration: "none", fontWeight: "700" },
  ".cm-completionDetail": {
    marginLeft: "auto",
    fontStyle: "normal",
    fontSize: "0.85em",
    color: onSurfaceVariant,
  },
  ".cm-tooltip-autocomplete li[aria-selected] .cm-completionDetail": { color: "inherit" },
  ".cm-wa-create .cm-completionLabel": { color: primary, fontWeight: "600" },
  ".cm-tooltip-autocomplete li[aria-selected].cm-wa-create .cm-completionLabel": {
    color: "inherit",
  },
};

const panels: Spec = {
  ".cm-panels": { backgroundColor: surface, color: onSurface, fontFamily: FONTS.sans },
  ".cm-panels.cm-panels-top": { borderBottom: `1px solid ${outlineVariant}` },
  ".cm-panel.cm-search": { padding: "8px 40px 8px 12px", fontSize: "15px" },
  ".cm-panel.cm-search label": { display: "inline-flex", alignItems: "center", gap: "4px" },
  ".cm-textfield": {
    font: "inherit",
    color: onSurface,
    backgroundColor: surface,
    border: `1px solid ${outlineVariant}`,
    borderRadius: "8px",
    padding: "6px 10px",
  },
  ".cm-button, .cm-button:active": {
    font: "inherit",
    backgroundImage: "none",
    backgroundColor: primaryContainer,
    color: onPrimaryContainer,
    border: "none",
    borderRadius: "8px",
    padding: "6px 12px",
  },
  ".cm-panel.cm-search [name=close]": { color: onSurfaceVariant, fontSize: "24px", padding: "4px" },
  ".cm-searchMatch": {
    backgroundColor: `color-mix(in srgb, ${tertiaryContainer} 70%, transparent)`,
    outline: "none",
  },
  ".cm-searchMatch.cm-searchMatch-selected": { backgroundColor: primaryContainer },
};

/** Colors, fonts and layout of the editor, all taken from CSS custom properties. */
export const editorTheme: Extension = EditorView.theme({
  ...layout,
  ...marks,
  ...tooltips,
  ...panels,
});

/** Theme, font and size from the app's settings. */
export function appearance(config: Config): Extension {
  const style = [
    `--wa-editor-font: ${FONTS[config.font]}`,
    `--wa-editor-size: ${config.fontSize}px`,
    `color-scheme: ${config.theme}`,
  ].join("; ");
  return [
    EditorView.darkTheme.of(config.theme === "dark"),
    EditorView.editorAttributes.of({ "data-theme": config.theme, style }),
  ];
}
