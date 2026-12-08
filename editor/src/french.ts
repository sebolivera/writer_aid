import { type SmartEdit, smartType } from "./typography";

/** Narrow no-break space (U+202F): inside guillemets and before `;` `!` `?`. */
export const THIN = " ";
/** No-break space (U+00A0): before `:`, the classic French rule. */
export const NBSP = " ";

const OPENERS = /[([{<]/u;
const SPACE_BEFORE: Readonly<Record<string, string>> = {
  ";": THIN,
  "!": THIN,
  "?": THIN,
  ":": NBSP,
};
const NO_SPACE_AFTER = /[;:!?([{<  ]/u;
const SCHEME = /(?:^|[([<])(?:https?|ftp|mailto|file|tel)$/iu;
const LINK = /:\/\/|^[([<]?www\./iu;

/** True when the line before the cursor has a `«` not yet closed by a `»`. */
function unclosed(line: string): boolean {
  return line.lastIndexOf("«") > line.lastIndexOf("»");
}

function guillemet(line: string): SmartEdit {
  const prev = line.slice(-1);
  if (prev === "" || OPENERS.test(prev)) {
    return { back: 0, insert: `«${THIN}` };
  }
  if (/\s/u.test(prev) && !unclosed(line)) {
    return { back: 0, insert: `«${THIN}` };
  }
  return { back: /\s/u.test(prev) ? 1 : 0, insert: `${THIN}»` };
}

/** The text after the last whitespace: a URL or a scheme being typed keeps its punctuation. */
function looksLikeLink(line: string, typed: string): boolean {
  const word = line.slice(line.search(/\S*$/u));
  return LINK.test(word) || (typed === ":" && SCHEME.test(word));
}

function spaced(line: string, typed: string, space: string): SmartEdit | null {
  const prev = line.slice(-1);
  if (prev === "" || NO_SPACE_AFTER.test(prev) || looksLikeLink(line, typed)) {
    return null;
  }
  if (prev !== " " && /\s/u.test(prev)) {
    return null;
  }
  if (typed === ":" && /\d/u.test(prev)) {
    return null;
  }
  return { back: prev === " " ? 1 : 0, insert: space + typed };
}

/**
 * French smart typography for `typed`, entered after `line` (the text of the line before the
 * cursor): `"` to `« ` or ` »` (narrow no-break spaces inside), a no-break space before `:`,
 * a narrow one before `;` `!` `?` (replacing a typed space), `'` to `’`; dashes and dots as
 * in English. Times (`10:30`), URLs and code spans being typed are left alone.
 */
export function frenchType(line: string, typed: string): SmartEdit | null {
  if (line.split("`").length % 2 === 0) {
    return null;
  }
  if (typed.length !== 1) {
    const curled = curlApostrophes(typed);
    return curled === typed ? null : { back: 0, insert: curled };
  }
  const space = SPACE_BEFORE[typed];
  if (space !== undefined) {
    return spaced(line, typed, space);
  }
  if (typed === '"') {
    return guillemet(line);
  }
  if (typed === "'") {
    return { back: 0, insert: "’" };
  }
  if (typed === " " && line.endsWith(`«${THIN}`)) {
    return { back: 0, insert: "" };
  }
  return smartType(line, typed);
}

/** `text` with its straight apostrophes curled; the length is kept (for IME words). */
export function curlApostrophes(text: string): string {
  return text.replaceAll("'", "’");
}
