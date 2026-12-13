import { type Affix, type AffixFile, parseAffixes, splitFlags } from "./aff";

/** The flags of one dictionary entry (a word may have several, for homonyms). */
type Flags = readonly string[];

const NONE: Flags = Object.freeze([]);

/** How a word was found: not at all, as a word that may be suggested, or one that may not. */
export type Found = "no" | "yes" | "hidden";

/** Reads the words of a `.dic` file: `word/FLAGS` per line after the count line. */
export function parseWords(text: string, file: AffixFile): Map<string, Flags[]> {
  const words = new Map<string, Flags[]>();
  const lines = text.split(/\r?\n/);
  for (let index = 1; index < lines.length; index += 1) {
    const line = (lines[index] ?? "").split(/[\t ]/, 1)[0] ?? "";
    const slash = line.search(/(?<!\\)\//);
    const word = (slash < 0 ? line : line.slice(0, slash)).replaceAll("\\/", "/");
    if (word === "") {
      continue;
    }
    const flags = slash < 0 ? NONE : splitFlags(line.slice(slash + 1), file.flagMode);
    const known = words.get(word);
    if (known) {
      known.push(flags);
    } else {
      words.set(word, [flags]);
    }
  }
  return words;
}

/** A Hunspell dictionary: an affix file and its words. Checks one exact spelling at a time. */
export class Dictionary {
  /** The affix rules, also used for suggestions. */
  readonly affixes: AffixFile;
  private readonly words: Map<string, Flags[]>;
  private readonly longestPrefix: number;
  private readonly longestSuffix: number;

  /** Builds a dictionary from the texts of its `.aff` and `.dic` files. */
  constructor(aff: string, dic: string) {
    this.affixes = parseAffixes(aff);
    this.words = parseWords(dic, this.affixes);
    this.longestPrefix = Math.max(0, ...[...this.affixes.prefixes.keys()].map((k) => k.length));
    this.longestSuffix = Math.max(0, ...[...this.affixes.suffixes.keys()].map((k) => k.length));
  }

  /** Whether `word`, exactly as written, is a word of this dictionary. */
  find(word: string): Found {
    const best: { found: Found } = { found: "no" };
    const take = (flags: Flags, extra: Flags = NONE): boolean => {
      const { forbidden, noSuggest } = this.affixes;
      if (flags.includes(forbidden)) {
        return false;
      }
      const hidden = flags.includes(noSuggest) || extra.includes(noSuggest);
      best.found = best.found === "yes" || !hidden ? "yes" : "hidden";
      return best.found === "yes";
    };
    this.plain(word, take);
    if (best.found !== "yes") {
      this.suffixed(word, null, take);
    }
    if (best.found !== "yes") {
      this.prefixed(word, take);
    }
    return best.found;
  }

  private entries(stem: string): Flags[] {
    return this.words.get(stem) ?? [];
  }

  private plain(word: string, take: (flags: Flags) => boolean): void {
    const { needAffix, onlyInCompound } = this.affixes;
    for (const flags of this.entries(word)) {
      if (!flags.includes(needAffix) && !flags.includes(onlyInCompound) && take(flags)) {
        return;
      }
    }
  }

  /** Suffix rules that could have made `word`, with the stem each one gives back. */
  private *unsuffix(word: string): Generator<[Affix, string]> {
    const longest = Math.min(this.longestSuffix, word.length);
    for (let size = 0; size <= longest; size += 1) {
      const end = word.slice(word.length - size);
      for (const rule of this.affixes.suffixes.get(end) ?? []) {
        const stem = word.slice(0, word.length - size) + rule.strip;
        if (stem !== "" && (!rule.condition || rule.condition.test(stem))) {
          yield [rule, stem];
        }
      }
    }
  }

  private suffixed(
    word: string,
    prefix: Affix | null,
    take: (f: Flags, e?: Flags) => boolean,
  ): void {
    for (const [rule, stem] of this.unsuffix(word)) {
      if (prefix && !(prefix.cross && rule.cross)) {
        continue;
      }
      for (const flags of this.entries(stem)) {
        const suffixOk = flags.includes(rule.flag) || prefix?.next.includes(rule.flag) === true;
        const prefixOk = !prefix || flags.includes(prefix.flag) || rule.next.includes(prefix.flag);
        if (
          suffixOk &&
          prefixOk &&
          !flags.includes(this.affixes.onlyInCompound) &&
          take(flags, rule.next)
        ) {
          return;
        }
      }
    }
  }

  /** Prefix rules that could have made `word`, with the stem each one gives back. */
  private *unprefix(word: string): Generator<[Affix, string]> {
    const longest = Math.min(this.longestPrefix, word.length - 1);
    for (let size = 1; size <= longest; size += 1) {
      for (const rule of this.affixes.prefixes.get(word.slice(0, size)) ?? []) {
        const stem = rule.strip + word.slice(size);
        if (!rule.condition || rule.condition.test(stem)) {
          yield [rule, stem];
        }
      }
    }
  }

  private prefixed(word: string, take: (f: Flags, e?: Flags) => boolean): void {
    for (const [rule, stem] of this.unprefix(word)) {
      if (this.entries(stem).some((flags) => flags.includes(rule.flag) && take(flags, rule.next))) {
        return;
      }
      this.suffixed(stem, rule, take);
    }
  }
}
