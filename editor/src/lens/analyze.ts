import { findFilters, findRepeats, type Repeat, type Span } from "./detect";
import { guessLanguage } from "./language";
import { findSentences, type Sentence, type Summary, summarize } from "./sentences";
import { type Language, LEXICONS, mask, tokenize } from "./words";

/** The edit lens language setting: a language, or a guess per page. */
export type LensLanguage = "auto" | Language;

/** What the lens marks in one stretch of text. */
export interface Analysis {
  language: Language;
  repeats: Repeat[];
  filters: Span[];
  sentences: Sentence[];
}

/** The language to use: the setting, or a guess from the page's text. */
export function resolveLanguage(setting: LensLanguage, text: string): Language {
  return setting === "auto" ? guessLanguage(text) : setting;
}

/** Repeats, filter words and sentences of `text`, which starts at `offset` in the page. */
export function analyze(text: string, language: Language, offset = 0): Analysis {
  const plain = mask(text);
  const lexicon = LEXICONS[language];
  return {
    language,
    repeats: findRepeats(tokenize(plain, offset), lexicon),
    filters: findFilters(plain, lexicon, offset),
    sentences: findSentences(plain, offset),
  };
}

/** Sentence count, average and longest of a whole page. */
export function pageSummary(text: string): Summary {
  return summarize(findSentences(mask(text)));
}
