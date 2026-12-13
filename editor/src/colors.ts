import type { Config } from "./config";

/*
 * Design tokens from the app. Each falls back to a CSS system color, which follows the
 * `color-scheme` the editor sets, so the editor stays readable without the tokens.
 */

/** Page background. */
export const surface = "var(--md-sys-color-surface, Canvas)";
/** Raised cards and menus. */
export const surfaceHigh = "var(--md-sys-color-surface-container-high, Canvas)";
/** Body text. */
export const onSurface = "var(--md-sys-color-on-surface, CanvasText)";
/** Secondary text: markup, comments, details. */
export const onSurfaceVariant = "var(--md-sys-color-on-surface-variant, GrayText)";
/** Accent: caret, links. */
export const primary = "var(--md-sys-color-primary, LinkText)";
/** Pills, selection, chosen suggestion. */
export const primaryContainer = "var(--md-sys-color-primary-container, Highlight)";
/** Text on {@link primaryContainer}. */
export const onPrimaryContainer = "var(--md-sys-color-on-primary-container, HighlightText)";
/** TK placeholders, search matches. */
export const tertiaryContainer = "var(--md-sys-color-tertiary-container, Mark)";
/** Links to missing pages. */
export const error = "var(--md-sys-color-error, ActiveText)";
/** Edit lens: medium sentences, filter-word underlines. */
export const secondary = "var(--md-sys-color-secondary, GrayText)";
/** Edit lens: filter-word tint. */
export const secondaryContainer = "var(--md-sys-color-secondary-container, Canvas)";
/** Edit lens: long sentences, repeated-word underlines. */
export const tertiary = "var(--md-sys-color-tertiary, LinkText)";
/** Text on {@link tertiaryContainer}. */
export const onTertiaryContainer = "var(--md-sys-color-on-tertiary-container, MarkText)";
/** Edit lens: short sentences. */
export const outline = "var(--md-sys-color-outline, GrayText)";
/** Hairlines around tooltips and panels. */
export const outlineVariant = "var(--md-sys-color-outline-variant, GrayText)";

/** Reading marks, one ink per kind: Fix deep blue, Cut red, far apart for every eye. */
export const MARK_INKS = {
  fix: "var(--wa-color-mark-fix, LinkText)",
  cut: error,
  check: "var(--wa-color-draft, LinkText)",
  idea: "var(--wa-color-idea, Mark)",
  good: "var(--wa-color-final, GrayText)",
} as const;

/** Font stacks for the `font` setting; the design tokens win when defined. */
export const FONTS: Readonly<Record<Config["font"], string>> = {
  serif: 'var(--wa-font-prose, "Literata", Georgia, serif)',
  sans: 'var(--wa-font-ui, "Atkinson Hyperlegible Next", system-ui, sans-serif)',
  mono: 'var(--wa-font-mono, "Atkinson Hyperlegible Mono", ui-monospace, monospace)',
};
