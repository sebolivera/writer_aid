import { type Language, LEXICONS, mask, tokenize } from "./words";

/** How much of the text the guess reads: plenty for a language, cheap on a long scene. */
const SAMPLE = 20_000;

function onlyIn(language: Language, other: Language): ReadonlySet<string> {
  const theirs = LEXICONS[other].stop;
  return new Set([...LEXICONS[language].stop].filter((word) => !theirs.has(word)));
}

const ENGLISH = onlyIn("en", "fr");
const FRENCH = onlyIn("fr", "en");

/** English or French, from which language's function words the text uses more; ties are English. */
export function guessLanguage(text: string): Language {
  let english = 0;
  let french = 0;
  for (const token of tokenize(mask(text.slice(0, SAMPLE)))) {
    if (ENGLISH.has(token.word)) {
      english++;
    } else if (FRENCH.has(token.word)) {
      french++;
    }
  }
  return french > english ? "fr" : "en";
}
