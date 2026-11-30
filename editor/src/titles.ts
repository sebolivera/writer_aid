import { fold } from "./fuzzy";
import { field, parseJson } from "./json";

/** A page the writer can link to, as sent by the app. */
export interface PageTitle {
  id: string;
  title: string;
  kind: string;
  aliases: readonly string[];
}

/** One searchable name of a page: its title or one of its aliases. */
export interface PageName {
  page: PageTitle;
  text: string;
  /** Lowercased, accent-free text with the same offsets as `text`. */
  folded: string;
  alias: boolean;
  /** Position of the page in the app's list. */
  rank: number;
}

/** Known pages, indexed for lookup and search. */
export interface Titles {
  /** Pages in the order the app gave them. */
  pages: readonly PageTitle[];
  /** Page by id. */
  byId: ReadonlyMap<string, PageTitle>;
  /** Page by folded title or alias; titles win over aliases, earlier pages over later ones. */
  byName: ReadonlyMap<string, PageTitle>;
  /** Every title, then every alias. */
  names: readonly PageName[];
}

function nameOf(page: PageTitle, text: string, alias: boolean, rank: number): PageName {
  return { page, text, folded: fold(text), alias, rank };
}

/** Indexes `pages`; later pages repeating an id are dropped. */
export function indexTitles(pages: readonly PageTitle[]): Titles {
  const byId = new Map<string, PageTitle>();
  for (const page of pages) {
    if (!byId.has(page.id)) {
      byId.set(page.id, page);
    }
  }
  const unique = [...byId.values()];
  const names = [
    ...unique.map((page, rank) => nameOf(page, page.title, false, rank)),
    ...unique.flatMap((page, rank) => page.aliases.map((alias) => nameOf(page, alias, true, rank))),
  ];
  const byName = new Map<string, PageTitle>();
  for (const name of names) {
    const key = name.folded.trim();
    if (key !== "" && !byName.has(key)) {
      byName.set(key, name.page);
    }
  }
  return { pages: unique, byId, byName, names };
}

/** No pages at all. */
export const EMPTY_TITLES: Titles = indexTitles([]);

function toPage(value: unknown): PageTitle[] {
  const id = field(value, "id");
  const title = field(value, "title");
  if (typeof id !== "string" || id === "" || typeof title !== "string") {
    return [];
  }
  const kind = field(value, "kind");
  const aliases = field(value, "aliases");
  const list: readonly unknown[] = Array.isArray(aliases) ? aliases : [];
  return [
    {
      id,
      title,
      kind: typeof kind === "string" ? kind : "",
      aliases: list.filter((alias): alias is string => typeof alias === "string" && alias !== ""),
    },
  ];
}

/** Reads the app's JSON array of `{id, title, kind, aliases}`; malformed entries are skipped. */
export function parseTitles(json: string): Titles {
  const value = parseJson(json);
  const items: readonly unknown[] = Array.isArray(value) ? value : [];
  return indexTitles(items.flatMap(toPage));
}

/** The page a `[[Title]]` link names, by title or alias, ignoring case and accents. */
export function resolveName(titles: Titles, name: string): PageTitle | undefined {
  return titles.byName.get(fold(name).trim());
}
