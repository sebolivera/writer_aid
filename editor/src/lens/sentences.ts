/** One sentence: where it is and how many words it has. */
export interface Sentence {
  from: number;
  to: number;
  words: number;
}

/** How long a sentence reads. */
export type Length = "short" | "medium" | "long" | "very-long";

/** Sentence lengths of a text. */
export interface Summary {
  sentences: number;
  /** Words per sentence, rounded. */
  average: number;
  /** The longest sentence, if any. */
  longest: Sentence | null;
}

const COUNTED = /[\p{L}\p{N}]+(?:['’-][\p{L}\p{N}]+)*/gu;
const END = /[.!?…]+(?:[\s\u00a0\u202f]*»|[»"”’)\]*_])*(?=\s|$)/gu;
const SKIPPED = /^\s*(?:#|>|\|)|^\s*(?:[*\-_]\s*){3,}$/;
const ABBREVIATIONS = new Set(["mr", "mrs", "ms", "dr", "st", "m", "mme", "mlle", "jr", "sr"]);

/** At most this many words is short, then medium, then long; more is very long. */
export const LIMITS = { short: 8, medium: 20, long: 30 } as const;

/** The length class of a sentence of `words` words. */
export function lengthOf(words: number): Length {
  if (words <= LIMITS.short) {
    return "short";
  }
  if (words <= LIMITS.medium) {
    return "medium";
  }
  return words <= LIMITS.long ? "long" : "very-long";
}

function words(text: string): number {
  let count = 0;
  for (const _ of text.matchAll(COUNTED)) {
    count++;
  }
  return count;
}

function abbreviated(line: string, at: number, mark: string): boolean {
  const before = /([\p{L}]+)$/u.exec(line.slice(0, at))?.[1] ?? "";
  return mark === "." && ABBREVIATIONS.has(before.toLowerCase());
}

/** The sentences of one paragraph line starting at `offset`. */
export function lineSentences(line: string, offset: number): Sentence[] {
  if (SKIPPED.test(line)) {
    return [];
  }
  const found: Sentence[] = [];
  let start = 0;
  const close = (end: number): void => {
    const piece = line.slice(start, end);
    const count = words(piece);
    if (count > 0) {
      const lead = piece.length - piece.trimStart().length;
      found.push({ from: offset + start + lead, to: offset + end, words: count });
    }
    start = end;
  };
  for (const match of line.matchAll(END)) {
    if (!abbreviated(line, match.index, match[0])) {
      close(match.index + match[0].length);
    }
  }
  close(line.length);
  return found;
}

/** The sentences of `text` (already masked), paragraph by paragraph, shifted by `offset`. */
export function findSentences(text: string, offset = 0): Sentence[] {
  const found: Sentence[] = [];
  let at = 0;
  for (const line of text.split("\n")) {
    found.push(...lineSentences(line, offset + at));
    at += line.length + 1;
  }
  return found;
}

/** Count, average and longest of `sentences`. */
export function summarize(sentences: readonly Sentence[]): Summary {
  let total = 0;
  let longest: Sentence | null = null;
  for (const sentence of sentences) {
    total += sentence.words;
    if (!longest || sentence.words > longest.words) {
      longest = sentence;
    }
  }
  const count = sentences.length;
  return { sentences: count, average: count === 0 ? 0 : Math.round(total / count), longest };
}
