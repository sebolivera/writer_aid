import { affixEncoding } from "./aff";
import { Dictionary } from "./dictionary";

/** Which dictionaries a page is checked with. */
export type SpellLanguage = "off" | "en" | "fr" | "both";

/** Dictionary files (`<name>.aff` and `<name>.dic`) for each language, in checking order. */
const FILES: Readonly<Record<"en" | "fr", readonly string[]>> = {
  en: ["en_US", "en_GB"],
  fr: ["fr"],
};

/** Dictionaries already loaded or loading, by URL prefix: each is read once per app run. */
const cache = new Map<string, Promise<Dictionary>>();

async function bytes(url: string): Promise<ArrayBuffer> {
  const reply = await fetch(url);
  if (!reply.ok) {
    throw new Error("dictionary missing");
  }
  return reply.arrayBuffer();
}

async function read(prefix: string): Promise<Dictionary> {
  const [aff, dic] = await Promise.all([bytes(`${prefix}.aff`), bytes(`${prefix}.dic`)]);
  const head = new TextDecoder("latin1").decode(aff.slice(0, 4096));
  const decoder = new TextDecoder(affixEncoding(head));
  return new Dictionary(decoder.decode(aff), decoder.decode(dic));
}

function dictionary(prefix: string): Promise<Dictionary> {
  let loading = cache.get(prefix);
  if (!loading) {
    loading = read(prefix);
    loading.catch(() => cache.delete(prefix));
    cache.set(prefix, loading);
  }
  return loading;
}

/** The file names checked for a language setting. */
export function filesFor(language: SpellLanguage): string[] {
  switch (language) {
    case "en":
      return [...FILES.en];
    case "fr":
      return [...FILES.fr];
    case "both":
      return [...FILES.en, ...FILES.fr];
    default:
      return [];
  }
}

/**
 * Loads the dictionaries of `language` from the app's own files under `base` (never a web
 * address: the bundle ships them). Resolves to those that loaded.
 */
export async function loadDictionaries(
  base: string,
  language: SpellLanguage,
): Promise<Dictionary[]> {
  const settled = await Promise.allSettled(
    filesFor(language).map((name) => dictionary(base + name)),
  );
  return settled.flatMap((result) => (result.status === "fulfilled" ? [result.value] : []));
}
