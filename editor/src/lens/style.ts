import { EditorView } from "@codemirror/view";
import {
  error,
  FONTS,
  onSurface,
  onSurfaceVariant,
  onTertiaryContainer,
  outlineVariant,
  primary,
  secondary,
  secondaryContainer,
  surface,
  surfaceHigh,
  tertiary,
  tertiaryContainer,
} from "../colors";

/*
 * Never color alone: repeats get a dotted underline, filter words a dashed one on a tint,
 * long sentences a faint tint; the card names each in words.
 */
const words = {
  ".cm-wa-repeat": {
    textDecorationLine: "underline",
    textDecorationStyle: "dotted",
    textDecorationColor: tertiary,
    textDecorationThickness: "2px",
    textUnderlineOffset: "0.22em",
  },
  ".cm-wa-repeat.cm-wa-repeat-on": {
    backgroundColor: tertiaryContainer,
    color: onTertiaryContainer,
    textDecorationStyle: "solid",
    borderRadius: "0.2em",
  },
  ".cm-wa-filter": {
    backgroundColor: `color-mix(in srgb, ${secondaryContainer} 70%, transparent)`,
    textDecorationLine: "underline",
    textDecorationStyle: "dashed",
    textDecorationColor: secondary,
    textDecorationThickness: "1.5px",
    textUnderlineOffset: "0.22em",
    borderRadius: "0.2em",
  },
};

const long = {
  ".cm-wa-long": {
    backgroundColor: `color-mix(in srgb, ${error} 9%, transparent)`,
    borderRadius: "0.2em",
  },
};

/* The card that says what a mark is: part of the app, never the system's tooltip. */
const card = {
  ".cm-tooltip.cm-wa-lens-tip": {
    maxWidth: "min(340px, calc(100vw - 32px))",
    padding: "8px 12px",
    borderRadius: "12px",
    border: `1px solid ${outlineVariant}`,
    backgroundColor: surfaceHigh,
    color: onSurface,
    boxShadow: "0 2px 6px rgb(0 0 0 / 0.18), 0 8px 24px rgb(0 0 0 / 0.12)",
    fontFamily: FONTS.sans,
    fontSize: "13px",
    lineHeight: "1.45",
  },
  ".cm-wa-lens-tip-item": { margin: "0", display: "flex", flexDirection: "column" },
  ".cm-wa-lens-tip-item + .cm-wa-lens-tip-item": {
    marginTop: "6px",
    paddingTop: "6px",
    borderTop: `1px solid ${outlineVariant}`,
  },
  ".cm-wa-lens-tip-title": { fontWeight: "600", alignSelf: "flex-start" },
  ".cm-wa-lens-tip-detail": { color: onSurfaceVariant },
  ".cm-wa-lens-tip-repeat": { ...words[".cm-wa-repeat"] },
  ".cm-wa-lens-tip-filter": { ...words[".cm-wa-filter"], padding: "0 0.2em" },
  ".cm-wa-lens-tip-long": { ...long[".cm-wa-long"], padding: "0 0.2em" },
};

const panel = {
  ".cm-panels-bottom": {
    borderTop: `1px solid ${outlineVariant}`,
    boxShadow: `0 24px 0 0 ${surface}`,
  },
  ".cm-wa-lens-panel": {
    display: "flex",
    flexWrap: "wrap",
    alignItems: "center",
    gap: "4px 12px",
    padding: "6px 16px",
    fontFamily: FONTS.sans,
    fontSize: "13px",
    lineHeight: "1.4",
    color: onSurfaceVariant,
    backgroundColor: surface,
  },
  ".cm-wa-lens-title": { color: onSurface, fontWeight: "600" },
  ".cm-wa-lens-longest": {
    font: "inherit",
    color: primary,
    background: "none",
    border: "none",
    padding: "4px 0",
    textDecoration: "underline",
    cursor: "pointer",
  },
};

/** Colors and shapes of the edit lens, from the design tokens. */
export const lensTheme = EditorView.theme({ ...words, ...long, ...card, ...panel });
