/** Replace the `back` characters before the cursor, plus what was typed, with `insert`. */
export interface SmartEdit {
  back: number;
  insert: string;
}

interface Rule {
  /** Tested against the line up to and including the typed text. */
  test: RegExp;
  /** How many characters at the end the rule replaces. */
  length: number;
  replace: (tail: string) => string;
}

const OPEN_BRACKET = /[\s([{<]/u;

const RULES: readonly Rule[] = [
  { test: /^\s*—-$/u, length: 2, replace: () => "---" },
  { test: /(?:^|[^-!])--$/u, length: 2, replace: () => "—" },
  { test: /(?:^|[^.])\.\.\.$/u, length: 3, replace: () => "…" },
  { test: /(?:^|[\s([{<])‘\d$/u, length: 2, replace: (tail) => `’${tail.slice(1)}` },
];

function opens(prev: string, quote: string): boolean {
  if (prev === "" || OPEN_BRACKET.test(prev)) {
    return true;
  }
  return quote === "'" ? prev === "“" : prev === "‘";
}

/** The curly form of a straight quote typed right after `prev` (empty at the start of a line). */
export function curl(quote: "'" | '"', prev: string): string {
  const opening = opens(prev, quote);
  if (quote === '"') {
    return opening ? "“" : "”";
  }
  return opening ? "‘" : "’";
}

/** `text` with its straight quotes curled, given the character before it; the length is kept. */
export function curlAll(prev: string, text: string): string {
  let out = "";
  let before = prev;
  for (const char of text) {
    const next = char === "'" || char === '"' ? curl(char, before) : char;
    out += next;
    before = next;
  }
  return out;
}

function applyRule(line: string, curled: string, rule: Rule): SmartEdit {
  const all = line + curled;
  const head = all.slice(0, all.length - rule.length);
  const replaced = rule.replace(all.slice(all.length - rule.length));
  const back = Math.max(0, line.length - head.length);
  return { back, insert: (head + replaced).slice(line.length - back) };
}

/**
 * English smart typography for `typed`, entered after `line` (the text of the line before the
 * cursor): curly quotes, `--` to an em dash, `...` to an ellipsis. Null keeps the input as is,
 * including inside a code span still being typed (an odd number of backticks before the cursor).
 */
export function smartType(line: string, typed: string): SmartEdit | null {
  if (line.split("`").length % 2 === 0) {
    return null;
  }
  const curled = curlAll(line.slice(-1), typed);
  const all = line + curled;
  const rule = RULES.find((candidate) => candidate.test.test(all));
  const edit = rule ? applyRule(line, curled, rule) : { back: 0, insert: curled };
  return edit.back === 0 && edit.insert === typed ? null : edit;
}
