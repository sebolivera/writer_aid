/** The word `TK` in uppercase, not part of a longer word. Group 1 is the character before it. */
export const TK_PATTERN = /(^|[^\p{L}\p{N}_])TK(?![\p{L}\p{N}_])/gu;

/** Offsets where the word `TK` starts in `text`. */
export function findTk(text: string): number[] {
  return [...text.matchAll(TK_PATTERN)].map((match) => match.index + (match[1] ?? "").length);
}

/**
 * `[from, to)` ranges of the `%%comments%%` in `text`, delimiters included.
 * Comments may span lines; an unclosed `%%` runs to the end of the text.
 */
export function findComments(text: string): Array<[number, number]> {
  const ranges: Array<[number, number]> = [];
  let start = text.indexOf("%%");
  while (start >= 0) {
    const close = text.indexOf("%%", start + 2);
    if (close < 0) {
      ranges.push([start, text.length]);
      break;
    }
    ranges.push([start, close + 2]);
    start = text.indexOf("%%", close + 2);
  }
  return ranges;
}
