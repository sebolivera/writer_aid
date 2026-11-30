/** How well a query matches a name: higher is better. `ranges` holds `[from, to)` pairs. */
export interface Match {
  score: number;
  ranges: number[];
}

const EXACT = 1000;
const PREFIX = 900;
const WORD = 800;
const INSIDE = 600;
const SCATTERED = 100;
const MAX_PENALTY = 50;

const QUOTES = new Map([
  ["‘", "'"],
  ["’", "'"],
  ["“", '"'],
  ["”", '"'],
]);
const MARKS = /\p{M}/gu;
const WORD_CHAR = /[\p{L}\p{N}]/u;

function foldChar(char: string): string {
  const quote = QUOTES.get(char);
  if (quote !== undefined) {
    return quote;
  }
  const lower = char.toLowerCase();
  if (char.charCodeAt(0) < 0x80) {
    return lower;
  }
  const base = lower.normalize("NFD").replace(MARKS, "");
  if (base.length === char.length) {
    return base;
  }
  return lower.length === char.length ? lower : char;
}

/** Lowercases, strips accents and straightens quotes, keeping the length (offsets stay valid). */
export function fold(text: string): string {
  let out = "";
  for (const char of text) {
    out += foldChar(char);
  }
  return out;
}

function isWordStart(name: string, index: number): boolean {
  return index === 0 || !WORD_CHAR.test(name.charAt(index - 1));
}

function addRange(ranges: number[], from: number, to: number): void {
  if (ranges.length > 0 && ranges[ranges.length - 1] === from) {
    ranges[ranges.length - 1] = to;
  } else {
    ranges.push(from, to);
  }
}

function nextHit(name: string, char: string, start: number, preferWords: boolean): number {
  const first = name.indexOf(char, start);
  if (!preferWords || first <= start) {
    return first;
  }
  for (let at = first; at >= 0; at = name.indexOf(char, at + 1)) {
    if (isWordStart(name, at)) {
      return at;
    }
  }
  return first;
}

function scattered(query: string, name: string, preferWords: boolean): Match | null {
  const ranges: number[] = [];
  let score = SCATTERED;
  let start = 0;
  for (const char of query) {
    const at = nextHit(name, char, start, preferWords);
    if (at < 0) {
      return null;
    }
    if (at === start && ranges.length > 0) {
      score += 5;
    } else if (isWordStart(name, at)) {
      score += 10;
    }
    addRange(ranges, at, at + char.length);
    start = at + char.length;
  }
  return { score: Math.min(score, INSIDE - MAX_PENALTY - 1), ranges };
}

function substringScore(name: string, at: number, length: number): number {
  if (at === 0) {
    return length === name.length ? EXACT : PREFIX - Math.min(MAX_PENALTY, name.length - length);
  }
  return (isWordStart(name, at) ? WORD : INSIDE) - Math.min(MAX_PENALTY, at);
}

/**
 * Matches a folded `query` against a folded `name`: whole name, prefix, word start, substring,
 * then characters in order (preferring word starts). Null when a query character is missing.
 */
export function fuzzyMatch(query: string, name: string): Match | null {
  if (query === "") {
    return { score: 0, ranges: [] };
  }
  const at = name.indexOf(query);
  if (at >= 0) {
    return { score: substringScore(name, at, query.length), ranges: [at, at + query.length] };
  }
  return scattered(query, name, true) ?? scattered(query, name, false);
}
