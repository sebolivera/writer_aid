import { EditorView } from "@codemirror/view";
import {
  error,
  FONTS,
  onSurface,
  onSurfaceVariant,
  onTertiaryContainer,
  outline,
  outlineVariant,
  primary,
  secondary,
  secondaryContainer,
  surface,
  tertiary,
  tertiaryContainer,
} from "../colors";

/*
 * Never color alone: repeats get a dotted underline, filter words a dashed one on a tint,
 * and sentence bars grow wider as sentences grow longer.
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

const bars = {
  ".cm-line.cm-wa-lensed": { position: "relative" },
  ".cm-wa-bars": {
    position: "absolute",
    top: "0.3em",
    bottom: "0.3em",
    right: "calc(100% + min(10px, var(--wa-editor-gutter) / 2 - 2px))",
    width: "6px",
    display: "flex",
    flexDirection: "column",
    alignItems: "flex-end",
    gap: "2px",
    pointerEvents: "none",
  },
  ".cm-wa-bar": { flexBasis: "0", minHeight: "3px", borderRadius: "2px" },
  ".cm-wa-bar-short": { width: "2px", backgroundColor: outline },
  ".cm-wa-bar-medium": { width: "3px", backgroundColor: secondary },
  ".cm-wa-bar-long": { width: "4px", backgroundColor: tertiary },
  ".cm-wa-bar-very-long": { width: "6px", backgroundColor: error },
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
export const lensTheme = EditorView.theme({ ...words, ...bars, ...panel });
