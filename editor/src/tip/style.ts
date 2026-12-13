import { EditorView } from "@codemirror/view";
import {
  FONTS,
  onPrimaryContainer,
  onSurface,
  onSurfaceVariant,
  outlineVariant,
  primary,
  primaryContainer,
  surfaceHigh,
} from "../colors";

const button = {
  font: "inherit",
  minHeight: "30px",
  cursor: "pointer",
  WebkitTapHighlightColor: "transparent",
};

/* Part of the app, never the system's tooltip: tokens only, rounded, raised, light and dark. */
export const tipTheme = EditorView.theme({
  ".cm-tooltip.cm-wa-tip": {
    boxSizing: "border-box",
    width: "max-content",
    maxWidth: "min(320px, calc(100vw - 32px))",
    padding: "10px 14px",
    borderRadius: "14px",
    border: `1px solid ${outlineVariant}`,
    backgroundColor: surfaceHigh,
    color: onSurface,
    boxShadow: "0 2px 6px rgb(0 0 0 / 0.16), 0 10px 28px rgb(0 0 0 / 0.14)",
    fontFamily: FONTS.sans,
    fontSize: "14px",
    lineHeight: "1.45",
    overflow: "visible",
  },
  ".cm-wa-tip p": { margin: "0" },
  ".cm-wa-tip-section + .cm-wa-tip-section": {
    marginTop: "8px",
    paddingTop: "8px",
    borderTop: `1px solid ${outlineVariant}`,
  },
  ".cm-wa-tip-heading": {
    display: "flex",
    alignItems: "center",
    gap: "6px",
    marginBottom: "2px",
    color: "var(--wa-tip-ink)",
    fontSize: "12px",
    fontWeight: "700",
    letterSpacing: "0.02em",
  },
  ".cm-wa-tip-heading::before": {
    content: '""',
    flex: "none",
    width: "8px",
    height: "8px",
    borderRadius: "50%",
    backgroundColor: "currentColor",
  },
  ".cm-wa-tip-title": { color: onSurface, fontSize: "16px", fontWeight: "700", lineHeight: "1.3" },
  ".cm-wa-tip-body": { color: onSurfaceVariant, overflowWrap: "anywhere" },
  ".cm-wa-tip-chips, .cm-wa-tip-actions": {
    display: "flex",
    flexWrap: "wrap",
    gap: "6px",
    marginTop: "8px",
  },
  ".cm-wa-tip-actions": { marginTop: "4px", marginBottom: "-4px" },
  ".cm-wa-tip-chip": {
    ...button,
    padding: "0 12px",
    borderRadius: "16px",
    border: `1px solid ${outlineVariant}`,
    backgroundColor: "transparent",
    color: onSurface,
    fontWeight: "600",
  },
  ".cm-wa-tip-action": {
    ...button,
    padding: "0 4px",
    marginLeft: "-4px",
    border: "none",
    borderRadius: "8px",
    backgroundColor: "transparent",
    color: primary,
    fontWeight: "600",
  },
  ".cm-wa-tip-chip:hover, .cm-wa-tip-chip:focus-visible, .cm-wa-tip-action:hover, .cm-wa-tip-action:focus-visible":
    { backgroundColor: primaryContainer, color: onPrimaryContainer, outline: "none" },
  "@media (pointer: coarse)": {
    ".cm-wa-tip-chip, .cm-wa-tip-action": { minHeight: "40px" },
  },
});
