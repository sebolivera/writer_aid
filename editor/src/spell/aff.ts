/** One prefix or suffix rule of a Hunspell affix file. */
export interface Affix {
  /** The flag a dictionary word carries to accept this affix. */
  flag: string;
  /** Whether it may combine with an affix of the other side. */
  cross: boolean;
  /** Characters removed from the stem before adding. */
  strip: string;
  /** Characters added to the stem. */
  add: string;
  /** What the stem must look like (anchored at the affix side), or null for any stem. */
  condition: RegExp | null;
  /** Flags the affixed word gets in turn (continuation classes). */
  next: string[];
}

/** The parts of a Hunspell `.aff` file the checker uses. */
export interface AffixFile {
  /** How flags are written: one character, two characters or comma-separated numbers. */
  flagMode: "char" | "long" | "num";
  /** Prefix rules by the text they add. */
  prefixes: Map<string, Affix[]>;
  /** Suffix rules by the text they add. */
  suffixes: Map<string, Affix[]>;
  /** Special flags: words that need an affix, are forbidden, keep their case, are never suggested. */
  needAffix: string;
  forbidden: string;
  keepCase: string;
  noSuggest: string;
  onlyInCompound: string;
  /** Characters tried when suggesting, most likely first. */
  tryChars: string;
  /** Common misspellings: `[wrong, right]`; `_` in `right` stands for a space. */
  replacements: Array<[string, string]>;
  /** Groups of related characters (`aàâ`). */
  related: string[];
}

/** Splits a flag field according to the file's `FLAG` mode. */
export function splitFlags(text: string, mode: AffixFile["flagMode"]): string[] {
  if (mode === "num") {
    return text.split(",").filter((flag) => flag !== "");
  }
  const chars = Array.from(text);
  if (mode === "char") {
    return chars;
  }
  const flags: string[] = [];
  for (let at = 0; at < chars.length; at += 2) {
    flags.push(chars.slice(at, at + 2).join(""));
  }
  return flags;
}

function escapeChar(char: string): string {
  return /[\\^$*+?()|{}/-]/.test(char) ? `\\${char}` : char;
}

/** A Hunspell condition (`[^aeiou]y`, `.`) as a regular expression at the start or end. */
export function condition(text: string, atEnd: boolean): RegExp | null {
  if (text === "." || text === "") {
    return null;
  }
  let source = "";
  let inClass = false;
  for (const char of text) {
    if (char === "[" || char === "]") {
      inClass = char === "[";
      source += char;
    } else if (char === "." && !inClass) {
      source += ".";
    } else if (char === "^" && inClass && source.endsWith("[")) {
      source += "^";
    } else {
      source += escapeChar(char);
    }
  }
  return new RegExp(atEnd ? `(?:${source})$` : `^(?:${source})`, "u");
}

function emptyFile(): AffixFile {
  return {
    flagMode: "char",
    prefixes: new Map(),
    suffixes: new Map(),
    needAffix: "",
    forbidden: "",
    keepCase: "",
    noSuggest: "",
    onlyInCompound: "",
    tryChars: "",
    replacements: [],
    related: [],
  };
}

const zero = (text: string): string => (text === "0" ? "" : text);

/** Whether each declared `PFX`/`SFX` flag combines with the other side. */
type Declared = Map<string, boolean>;

function addRule(file: AffixFile, parts: string[], declared: Declared): void {
  const [kind = "", flag = "", strip = "", addField = "", cond = "."] = parts;
  const key = `${kind} ${flag}`;
  const cross = declared.get(key);
  if (cross === undefined) {
    declared.set(key, strip === "Y");
    return;
  }
  const slash = addField.indexOf("/");
  const add = zero(slash < 0 ? addField : addField.slice(0, slash));
  const suffix = kind === "SFX";
  const rule: Affix = {
    flag,
    cross,
    strip: zero(strip),
    add,
    condition: condition(cond, suffix),
    next: slash < 0 ? [] : splitFlags(addField.slice(slash + 1), file.flagMode),
  };
  const table = suffix ? file.suffixes : file.prefixes;
  table.set(add, [...(table.get(add) ?? []), rule]);
}

const SPECIAL: Record<string, keyof AffixFile> = {
  NEEDAFFIX: "needAffix",
  FORBIDDENWORD: "forbidden",
  KEEPCASE: "keepCase",
  NOSUGGEST: "noSuggest",
  ONLYINCOMPOUND: "onlyInCompound",
};

function readLine(file: AffixFile, parts: string[], declared: Declared): void {
  const [key = "", first = "", second = ""] = parts;
  const special = SPECIAL[key];
  if (key === "PFX" || key === "SFX") {
    addRule(file, parts, declared);
  } else if (special) {
    Reflect.set(file, special, first);
  } else if (key === "FLAG") {
    file.flagMode = first === "long" ? "long" : first === "num" ? "num" : "char";
  } else if (key === "TRY") {
    file.tryChars = first;
  } else if (key === "REP" && second !== "") {
    file.replacements.push([first, second]);
  } else if (key === "MAP" && second === "" && !/^\d+$/.test(first)) {
    file.related.push(first);
  }
}

/** Reads the text of an `.aff` file; unknown lines are skipped. */
export function parseAffixes(text: string): AffixFile {
  const file = emptyFile();
  const declared: Declared = new Map();
  for (const line of text.split(/\r?\n/)) {
    const parts = line.trim().split(/\s+/);
    if (parts[0] !== undefined && !parts[0].startsWith("#")) {
      readLine(file, parts, declared);
    }
  }
  return file;
}

/** The `SET` encoding named in the first lines of an `.aff` file (`UTF-8` when absent). */
export function affixEncoding(head: string): string {
  const found = /^SET\s+(\S+)/m.exec(head);
  const name = (found?.[1] ?? "UTF-8").toUpperCase();
  return name === "UTF-8" ? "utf-8" : name.replace(/^ISO8859/, "ISO-8859");
}
