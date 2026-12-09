import { stem } from "./stem";
import type { Lexicon, Token } from "./words";

/** How many words back a repeat is still noticed. */
export const REPEAT_WINDOW = 40;

/** Shorter words are never counted as repeated. */
const MIN_LETTERS = 3;

/** A word used again nearby; every use in one chain of repeats shares a `group`. */
export interface Repeat {
  from: number;
  to: number;
  group: number;
}

/** A filter word or phrase. */
export interface Span {
  from: number;
  to: number;
}

interface Seen {
  index: number;
  group: number;
  token: Token;
  marked: boolean;
}

function counts(token: Token, lexicon: Lexicon): boolean {
  return (
    !token.name &&
    [...token.word].length >= MIN_LETTERS &&
    !lexicon.stop.has(token.word) &&
    !lexicon.filterWords.has(token.word)
  );
}

/**
 * Content words (no stop or filter words, no names) whose light stem was used within the last
 * `window` words, each use once, in text order. `firstGroup` numbers the chains.
 */
export function findRepeats(
  tokens: readonly Token[],
  lexicon: Lexicon,
  window = REPEAT_WINDOW,
  firstGroup = 0,
): Repeat[] {
  const repeats: Repeat[] = [];
  const last = new Map<string, Seen>();
  let nextGroup = firstGroup;
  tokens.forEach((token, index) => {
    if (!counts(token, lexicon)) {
      return;
    }
    const key = stem(token.word, lexicon.language);
    const seen = last.get(key);
    if (seen && index - seen.index <= window) {
      if (!seen.marked) {
        repeats.push({ from: seen.token.from, to: seen.token.to, group: seen.group });
      }
      repeats.push({ from: token.from, to: token.to, group: seen.group });
      last.set(key, { index, group: seen.group, token, marked: true });
    } else {
      last.set(key, { index, group: nextGroup++, token, marked: false });
    }
  });
  return repeats.sort((a, b) => a.from - b.from);
}

/** Filter words and phrases in `text` (already masked), shifted by `offset`. */
export function findFilters(text: string, lexicon: Lexicon, offset = 0): Span[] {
  lexicon.filter.lastIndex = 0;
  return [...text.matchAll(lexicon.filter)].map((match) => ({
    from: offset + match.index,
    to: offset + match.index + match[0].length,
  }));
}
