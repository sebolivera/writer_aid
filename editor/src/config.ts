import { field, parseObject } from "./json";
import type { LensLanguage } from "./lens/analyze";
import type { SpellLanguage } from "./spell/load";

/** Editor appearance and behavior chosen by the app. */
export interface Config {
  theme: "light" | "dark";
  font: "serif" | "sans" | "mono";
  fontSize: number;
  focusMode: boolean;
  typewriter: boolean;
  typography: "en" | "fr" | "none";
  /** Edit lens: repeated words, filter words and sentence lengths. */
  lens: boolean;
  lensLanguage: LensLanguage;
  /** Rendered Markdown: markup hidden except on the lines being edited. */
  rendered: boolean;
  /** Spelling dictionaries: off, English, French or both. */
  spelling: SpellLanguage;
  /** Words added to the spelling dictionary (kept in the vault). */
  spellWords: readonly string[];
  /** Where the bundled dictionaries are served: an absolute path of the app, never a web address. */
  dictionaries: string;
  /** Reading marks highlighted on the text. */
  marks: boolean;
  /** Draft hat: lens, spelling, reading marks and cards hidden; the other settings are kept. */
  draft: boolean;
  placeholder: string;
  editContext: boolean;
}

/** Settings used for anything the app leaves out. */
export const DEFAULT_CONFIG: Readonly<Config> = {
  theme: "light",
  font: "serif",
  fontSize: 19,
  focusMode: false,
  typewriter: false,
  typography: "en",
  lens: false,
  lensLanguage: "auto",
  rendered: true,
  spelling: "off",
  spellWords: [],
  dictionaries: "/assets/dict/",
  marks: true,
  draft: false,
  placeholder: "",
  editContext: true,
};

const MIN_FONT_SIZE = 10;
const MAX_FONT_SIZE = 48;

/** Reads a JSON object of settings on top of `base`; unknown keys and invalid values are ignored. */
export function parseConfig(json: string, base: Readonly<Config>): Config {
  const raw = parseObject(json);
  return {
    theme: oneOf(field(raw, "theme"), ["light", "dark"], base.theme),
    font: oneOf(field(raw, "font"), ["serif", "sans", "mono"], base.font),
    fontSize: fontSize(field(raw, "fontSize"), base.fontSize),
    focusMode: flag(field(raw, "focusMode"), base.focusMode),
    typewriter: flag(field(raw, "typewriter"), base.typewriter),
    typography: oneOf(field(raw, "typography"), ["en", "fr", "none"], base.typography),
    lens: flag(field(raw, "lens"), base.lens),
    lensLanguage: oneOf(field(raw, "lensLanguage"), ["auto", "en", "fr"], base.lensLanguage),
    rendered: flag(field(raw, "rendered"), base.rendered),
    spelling: oneOf(field(raw, "spelling"), ["off", "en", "fr", "both"], base.spelling),
    spellWords: words(field(raw, "spellWords"), base.spellWords),
    dictionaries: localPath(field(raw, "dictionaries"), base.dictionaries),
    marks: flag(field(raw, "marks"), base.marks),
    draft: flag(field(raw, "draft"), base.draft),
    placeholder: text(field(raw, "placeholder"), base.placeholder),
    editContext: flag(field(raw, "editContext"), base.editContext),
  };
}

function oneOf<T extends string>(value: unknown, allowed: readonly T[], fallback: T): T {
  return allowed.find((item) => item === value) ?? fallback;
}

function flag(value: unknown, fallback: boolean): boolean {
  return typeof value === "boolean" ? value : fallback;
}

function text(value: unknown, fallback: string): string {
  return typeof value === "string" ? value : fallback;
}

function words(value: unknown, fallback: readonly string[]): readonly string[] {
  if (!Array.isArray(value)) {
    return fallback;
  }
  return value.filter((word): word is string => typeof word === "string" && word !== "");
}

/** Only an absolute path on the app's own origin (`/…/`), so dictionaries never come from the web. */
function localPath(value: unknown, fallback: string): string {
  return typeof value === "string" && /^\/(?!\/)[^:?#]*\/$/.test(value) ? value : fallback;
}

function fontSize(value: unknown, fallback: number): number {
  if (typeof value !== "number" || !Number.isFinite(value)) {
    return fallback;
  }
  return Math.min(MAX_FONT_SIZE, Math.max(MIN_FONT_SIZE, value));
}
