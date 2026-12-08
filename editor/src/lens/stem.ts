import type { Language } from "./words";

/*
 * Light stemming: enough for "walked" and "walking" (or "regardait" and "regarder") to count
 * as the same word, never a dictionary. Both forms of a pair go through the same steps, so a
 * crude stem still compares well.
 */

const MIN_STEM = 3;

const EN_SUFFIXES = ["ingly", "edly", "ness", "ing", "ed", "ly", "er", "est"];
const FR_SUFFIXES = [
  "issements",
  "issement",
  "eraient",
  "assions",
  "erions",
  "assent",
  "ements",
  "ement",
  "ations",
  "ation",
  "aient",
  "erait",
  "èrent",
  "euse",
  "eux",
  "ions",
  "ante",
  "ant",
  "ait",
  "ais",
  "ent",
  "ées",
  "ée",
  "és",
  "er",
  "ez",
  "é",
  "e",
];

function cut(word: string, suffixes: readonly string[]): string {
  for (const suffix of suffixes) {
    if (word.endsWith(suffix) && word.length - suffix.length >= MIN_STEM) {
      return word.slice(0, -suffix.length);
    }
  }
  return word;
}

function undouble(word: string): string {
  const last = word.at(-1) ?? "";
  return word.length > MIN_STEM && /[bcdfgklmnprstz]/.test(last) && word.at(-2) === last
    ? word.slice(0, -1)
    : word;
}

function englishStem(word: string): string {
  let w = word.replace(/'s$/, "");
  if (w.length > 4 && w.endsWith("ies")) {
    w = `${w.slice(0, -3)}y`;
  } else if (w.length > 4 && /(?:ss|sh|ch|x)es$/.test(w)) {
    w = w.slice(0, -2);
  } else if (w.length > MIN_STEM && w.endsWith("s") && !/(?:ss|us|is)$/.test(w)) {
    w = w.slice(0, -1);
  }
  w = cut(w, EN_SUFFIXES);
  if (w.length > MIN_STEM && w.endsWith("e")) {
    w = w.slice(0, -1);
  }
  return undouble(w);
}

function frenchStem(word: string): string {
  let w = word;
  if (w.length > MIN_STEM && /[sx]$/.test(w)) {
    w = w.slice(0, -1);
  }
  return undouble(cut(w, FR_SUFFIXES));
}

/** The light stem of a lowercase word. */
export function stem(word: string, language: Language): string {
  return language === "fr" ? frenchStem(word) : englishStem(word);
}
