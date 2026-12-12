import { capitalize, casing, type Speller, straighten } from "./speller";

/** At most this many suggestions are offered. */
const MAX = 6;
/** Characters tried when a dictionary names none. */
const FALLBACK_TRY = "esianrtolcdugmphbyfvkwz";

/** Spellings one edit away from `word`: swapped, missing, extra or wrong letters. */
export function oneEdit(word: string, letters: string): string[] {
  const chars = Array.from(word);
  const tried = Array.from(new Set(Array.from(letters)));
  const out: string[] = [];
  for (let at = 0; at < chars.length; at += 1) {
    const before = chars.slice(0, at).join("");
    const after = chars.slice(at + 1).join("");
    if (at + 1 < chars.length) {
      out.push(before + (chars[at + 1] ?? "") + (chars[at] ?? "") + chars.slice(at + 2).join(""));
    }
    out.push(before + after);
    for (const letter of tried) {
      if (letter !== chars[at]) {
        out.push(before + letter + after);
      }
    }
  }
  for (let at = 0; at <= chars.length; at += 1) {
    for (const letter of tried) {
      out.push(chars.slice(0, at).join("") + letter + chars.slice(at).join(""));
    }
  }
  return out;
}

/** Spellings from the dictionaries' tables: common mistakes (`REP`) and related letters (`MAP`). */
export function tableEdits(word: string, speller: Speller): string[] {
  const out: string[] = [];
  for (const dictionary of speller.dictionaries) {
    for (const [wrong, right] of dictionary.affixes.replacements) {
      for (let at = word.indexOf(wrong); at >= 0; at = word.indexOf(wrong, at + 1)) {
        out.push(word.slice(0, at) + right.replaceAll("_", " ") + word.slice(at + wrong.length));
      }
    }
    const chars = Array.from(word);
    for (const group of dictionary.affixes.related) {
      chars.forEach((char, at) => {
        if (!group.includes(char)) {
          return;
        }
        for (const other of Array.from(group)) {
          if (other !== char) {
            out.push([...chars.slice(0, at), other, ...chars.slice(at + 1)].join(""));
          }
        }
      });
    }
  }
  return out;
}

/** Two words where one was typed: `alot` → `a lot`. */
function splits(word: string): string[] {
  const chars = Array.from(word);
  const out: string[] = [];
  for (let at = 1; at < chars.length; at += 1) {
    out.push(`${chars.slice(0, at).join("")} ${chars.slice(at).join("")}`);
  }
  return out;
}

function valid(candidate: string, speller: Speller): boolean {
  const parts = candidate.split(" ");
  return parts.every((part) => part !== "" && speller.suggestable(part));
}

/** Gives the suggestion the casing of what was typed. */
function recase(candidate: string, typed: string): string {
  const kind = casing(typed);
  if (kind === "upper") {
    return candidate.toUpperCase();
  }
  return kind === "title" ? capitalize(candidate) : candidate;
}

/** Up to six spellings for a misspelled `word`, likeliest first; empty when none is close. */
export function suggest(word: string, speller: Speller): string[] {
  const typed = straighten(word);
  const lower = typed.toLowerCase();
  const letters = speller.dictionaries.map((d) => d.affixes.tryChars).join("") || FALLBACK_TRY;
  const found = new Set<string>();
  const groups = [
    () => tableEdits(lower, speller),
    () => oneEdit(lower, letters.toLowerCase()),
    () => splits(lower),
  ];
  for (const group of groups) {
    for (const candidate of group()) {
      if (candidate !== lower && valid(candidate, speller)) {
        found.add(recase(candidate, typed));
      }
      if (found.size >= MAX) {
        return [...found];
      }
    }
  }
  return [...found];
}
