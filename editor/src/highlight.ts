import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { tags } from "@lezer/highlight";
import { FONTS, onSurfaceVariant, primary } from "./colors";

/** Markdown styling: larger headings, italic and bold emphasis, quiet markup, quotes. */
export const markdownHighlighting = syntaxHighlighting(
  HighlightStyle.define([
    { tag: tags.heading1, fontSize: "1.6em", fontWeight: "700", lineHeight: "1.3" },
    { tag: tags.heading2, fontSize: "1.35em", fontWeight: "700", lineHeight: "1.35" },
    { tag: tags.heading3, fontSize: "1.15em", fontWeight: "700" },
    { tag: [tags.heading4, tags.heading5, tags.heading6], fontWeight: "700" },
    { tag: tags.emphasis, fontStyle: "italic" },
    { tag: tags.strong, fontWeight: "700" },
    { tag: tags.strikethrough, textDecoration: "line-through" },
    { tag: tags.quote, color: onSurfaceVariant, fontStyle: "italic" },
    {
      tag: [tags.processingInstruction, tags.contentSeparator, tags.labelName, tags.comment],
      color: onSurfaceVariant,
    },
    { tag: tags.monospace, fontFamily: FONTS.mono, fontSize: "0.9em" },
    { tag: [tags.link, tags.url], color: primary },
  ]),
);
