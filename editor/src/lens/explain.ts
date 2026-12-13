import type { Analysis } from "./analyze";
import { LIMITS, type Sentence } from "./sentences";

/** One thing the lens found, said in words. */
export interface Issue {
  kind: "repeat" | "filter" | "long";
  /** A short name: "Repeated word". */
  title: string;
  /** What it is about: "“glass” also appears 12 words earlier." */
  detail: string;
}

/** The issues at one spot, and the text they hang on. */
export interface Found {
  from: number;
  to: number;
  /** Stays the same while the pointer moves over the same issues. */
  key: string;
  issues: Issue[];
  /** Show the card below the text, so it never hides an earlier use of a repeated word. */
  below?: boolean;
}

/** The text of the page between two positions. */
export type Slice = (from: number, to: number) => string;

const WORD = /[\p{L}\p{N}]+(?:['’-][\p{L}\p{N}]+)*/gu;

const TEXTS = {
  en: {
    repeat: "Repeated word",
    filter: "Filter word",
    long: "Long sentence",
    quote: (word: string) => `“${word}”`,
    again: (word: string, words: number, before: boolean, form: string) =>
      `${word} also appears ${words} ${words === 1 ? "word" : "words"} ${before ? "earlier" : "later"}${form === "" ? "" : `, as ${form}`}.`,
    weakens: (word: string) => `${word} often weakens the sentence.`,
    count: (words: number) => `${words} words. Consider splitting it.`,
  },
  fr: {
    repeat: "Mot répété",
    filter: "Mot filtre",
    long: "Phrase longue",
    quote: (word: string) => `« ${word} »`,
    again: (word: string, words: number, before: boolean, form: string) =>
      `${word} apparaît aussi ${words} ${words === 1 ? "mot" : "mots"} ${before ? "plus tôt" : "plus loin"}${form === "" ? "" : `, sous la forme ${form}`}.`,
    weakens: (word: string) => `${word} affaiblit souvent la phrase.`,
    count: (words: number) => `${words} mots. Pensez à la couper.`,
  },
} as const;

function countWords(text: string): number {
  let count = 0;
  for (const _ of text.matchAll(WORD)) {
    count++;
  }
  return count;
}

function repeatIssue(analysis: Analysis, pos: number, slice: Slice): Found | null {
  const here = analysis.repeats.find((r) => r.from <= pos && pos <= r.to);
  if (!here) {
    return null;
  }
  let best: { words: number; before: boolean; from: number; to: number } | null = null;
  for (const other of analysis.repeats) {
    if (other.group !== here.group || other.from === here.from) {
      continue;
    }
    const before = other.from < here.from;
    const gap = before ? slice(other.to, here.from) : slice(here.to, other.from);
    const words = countWords(gap) + 1;
    if (!best || words < best.words) {
      best = { words, before, from: other.from, to: other.to };
    }
  }
  if (!best) {
    return null;
  }
  const t = TEXTS[analysis.language];
  const word = slice(here.from, here.to);
  const other = slice(best.from, best.to);
  const form = other.toLowerCase() === word.toLowerCase() ? "" : t.quote(other);
  const detail = t.again(t.quote(word), best.words, best.before, form);
  return {
    from: here.from,
    to: here.to,
    key: `r${here.from}`,
    issues: [{ kind: "repeat", title: t.repeat, detail }],
    below: best.before,
  };
}

function filterIssue(analysis: Analysis, pos: number, slice: Slice): Found | null {
  const here = analysis.filters.find((f) => f.from <= pos && pos <= f.to);
  if (!here) {
    return null;
  }
  const t = TEXTS[analysis.language];
  const detail = t.weakens(t.quote(slice(here.from, here.to)));
  return {
    from: here.from,
    to: here.to,
    key: `f${here.from}`,
    issues: [{ kind: "filter", title: t.filter, detail }],
  };
}

/** The sentences the lens calls long: more than `LIMITS.long` words. */
export function longSentences(analysis: Analysis): Sentence[] {
  return analysis.sentences.filter((s) => s.words > LIMITS.long);
}

/**
 * What the lens says about position `pos`, in the page's language: a repeated or filter
 * word, and the long sentence around it. `null` when nothing is marked there.
 */
export function issuesAt(analysis: Analysis, pos: number, slice: Slice): Found | null {
  const word = repeatIssue(analysis, pos, slice) ?? filterIssue(analysis, pos, slice);
  const long = longSentences(analysis).find((s) => s.from <= pos && pos < s.to);
  if (!long) {
    return word;
  }
  const t = TEXTS[analysis.language];
  const issue: Issue = { kind: "long", title: t.long, detail: t.count(long.words) };
  if (word) {
    return { ...word, key: `${word.key}s${long.from}`, issues: [...word.issues, issue] };
  }
  return { from: pos, to: pos, key: `s${long.from}`, issues: [issue] };
}
