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
export const lensTheme = EditorView.theme({ ...words, ...long, ...panel });
