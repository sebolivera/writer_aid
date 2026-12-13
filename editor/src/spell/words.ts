import { syntaxTree } from "@codemirror/language";
import type { EditorState } from "@codemirror/state";
import { findLinks } from "../links";

/** A word of the text to check. */
export interface Word {
  from: number;
  to: number;
  text: string;
}

/** Letters, with apostrophes and hyphens inside (`can’t`, `l’archive`, `porte-monnaie`). */
const WORD = /[\p{L}\p{M}\p{N}]+(?:['’ʼ-][\p{L}\p{M}\p{N}]+)*/gu;
/** Web and mail addresses written without Markdown. */
const ADDRESS = /\b(?:[a-z][a-z0-9+.-]*:\/\/|www\.)\S+|[^\s@<>()[\]]+@[^\s@<>()[\]]+\.[a-z]{2,}/giu;
/** Syntax nodes whose text is never checked. */
const SKIPPED = new Set([
  "InlineCode",
  "FencedCode",
  "CodeBlock",
  "URL",
  "Autolink",
  "HTMLTag",
  "HTMLBlock",
  "LinkLabel",
  "LinkReference",
  "Image",
  "CommentBlock",
]);

/** Whether a word is checked: no digits, more than one letter, not the `TK` marker. */
export function checkable(text: string): boolean {
  return !/\p{N}/u.test(text) && Array.from(text).length > 1 && text !== "TK";
}

/** The words of `text` (starting at offset `base`) outside the `skip` ranges. */
export function wordsIn(text: string, base: number, skip: Array<[number, number]>): Word[] {
  const local = [...skip];
  for (const match of text.matchAll(ADDRESS)) {
    local.push([base + match.index, base + match.index + match[0].length]);
  }
  const words: Word[] = [];
  for (const match of text.matchAll(WORD)) {
    const from = base + match.index;
    const to = from + match[0].length;
    if (checkable(match[0]) && !local.some(([a, b]) => from < b && to > a)) {
      words.push({ from, to, text: match[0] });
    }
  }
  return words;
}

/** Ranges never checked between `from` and `to`: code, addresses, `[[links]]`, HTML. */
export function skippedRanges(
  state: EditorState,
  from: number,
  to: number,
): Array<[number, number]> {
  const ranges: Array<[number, number]> = [];
  syntaxTree(state).iterate({
    from,
    to,
    enter: (node) => {
      if (SKIPPED.has(node.name)) {
        ranges.push([node.from, node.to]);
        return false;
      }
      return undefined;
    },
  });
  for (let pos = from; pos <= to; ) {
    const line = state.doc.lineAt(pos);
    for (const link of findLinks(line.text, line.from)) {
      ranges.push([link.from, link.to]);
    }
    pos = line.to + 1;
  }
  return ranges;
}

/** The words to check between `from` and `to`, whole lines. */
export function wordsToCheck(state: EditorState, from: number, to: number): Word[] {
  const start = state.doc.lineAt(from).from;
  const end = state.doc.lineAt(to).to;
  return wordsIn(state.sliceDoc(start, end), start, skippedRanges(state, start, end));
}

/** The checkable word touching `pos`, if any (for the context menu). */
export function wordAt(state: EditorState, pos: number): Word | null {
  const line = state.doc.lineAt(pos);
  const words = wordsIn(line.text, line.from, skippedRanges(state, line.from, line.to));
  return words.find((word) => pos >= word.from && pos <= word.to) ?? null;
}
