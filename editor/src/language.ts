import { markdownLanguage } from "@codemirror/lang-markdown";
import { Language, LanguageSupport } from "@codemirror/language";
import type { MarkdownParser } from "@lezer/markdown";

const parser = (markdownLanguage.parser as MarkdownParser).configure({
  remove: ["SetextHeading"],
});

/**
 * Markdown (GFM) for prose, without setext headings: a `---` under a line of text is a
 * horizontal rule, never that line's heading underline.
 */
export const proseMarkdown = new LanguageSupport(
  new Language(markdownLanguage.data, parser, [], "markdown"),
);
