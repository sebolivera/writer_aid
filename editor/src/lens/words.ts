import en from "./en.json";
import fr from "./fr.json";

/** A language the edit lens knows. */
export type Language = "en" | "fr";

/** One word of the text: where it is and how it compares. */
export interface Token {
  from: number;
  to: number;
  /** Lowercase, with a French elision (`l’`, `qu’`…) removed. */
  word: string;
  /** Capitalized inside a sentence: probably a name. */
  name: boolean;
}

/** The word lists of one language (`en.json`, `fr.json`). */
export interface Lexicon {
  readonly language: Language;
  /** Function words never counted as repeated. */
  readonly stop: ReadonlySet<string>;
  /** Single filter words, also never counted as repeated. */
  readonly filterWords: ReadonlySet<string>;
  /** Every filter word or phrase, case-blind, on word boundaries (flags `giu`). */
  readonly filter: RegExp;
}

interface WordLists {
  stop: string[];
  filter: string[];
}

const ALNUM = "\\p{L}\\p{N}";
const ELISION = /^(?:l|d|j|m|t|s|c|n|qu|jusqu|lorsqu|puisqu)['’](?=\p{L})/u;

/** Curly apostrophes as straight ones, lowercase. */
export function fold(text: string): string {
  return text.toLowerCase().replaceAll("’", "'");
}

function phrasePattern(phrase: string): string {
  return fold(phrase)
    .replace(/[.*+?^${}()|[\]\\]/g, "\\$&")
    .replaceAll("'", "['’]")
    .replace(/ +/g, "\\s+");
}

function lexicon(language: Language, lists: WordLists): Lexicon {
  const phrases = [...lists.filter].sort((a, b) => b.length - a.length).map(phrasePattern);
  return {
    language,
    stop: new Set(lists.stop.map(fold)),
    filterWords: new Set(lists.filter.filter((item) => !item.includes(" ")).map(fold)),
    filter: new RegExp(`(?<![${ALNUM}])(?:${phrases.join("|")})(?![${ALNUM}])`, "giu"),
  };
}

/** The word lists of each language. */
export const LEXICONS: Readonly<Record<Language, Lexicon>> = {
  en: lexicon("en", en),
  fr: lexicon("fr", fr),
};

const HIDDEN = /\[\[[^\]\n]*\]\]|%%[\s\S]*?(?:%%|$)|`[^`\n]*`|https?:\/\/\S+|<[^>\n]*>/g;

/** `text` with links, comments, code and web addresses blanked out (same length and lines). */
export function mask(text: string): string {
  return text.replace(HIDDEN, (found) => found.replace(/[^\n]/g, " "));
}

const WORD = /\p{L}+(?:['’]\p{L}+)*/gu;
const SENTENCE_END = /[.!?…\n]/;

/** The words of `text` (already masked), with positions shifted by `offset`. */
export function tokenize(text: string, offset = 0): Token[] {
  const tokens: Token[] = [];
  let previousEnd = -1;
  for (const match of text.matchAll(WORD)) {
    const raw = match[0];
    const start = previousEnd < 0 || SENTENCE_END.test(text.slice(previousEnd, match.index));
    const word = fold(raw).replace(ELISION, "");
    const first = raw.charAt(0);
    tokens.push({
      from: offset + match.index,
      to: offset + match.index + raw.length,
      word,
      name: !start && first !== first.toLowerCase(),
    });
    previousEnd = match.index + raw.length;
  }
  return tokens;
}
