/** A `[[…]]` wiki link found in a line of text. */
export interface WikiLink {
  /** Offset of the opening `[[`. */
  from: number;
  /** Offset just after the closing `]]`. */
  to: number;
  /** True for `[[@id]]` links, false for `[[Title]]` links. */
  byId: boolean;
  /** The page id, or the title as written. */
  target: string;
  /** Trimmed text after `|`; empty when absent. */
  label: string;
}

/** Group 1: page id (26 lowercase Crockford base32 characters). Group 2: title. Group 3: label. */
const LINK = /\[\[(?:@([0-7][0-9a-hjkmnp-tv-z]{25})|([^[\]|\n]+))(?:\|([^[\]|\n]*))?\]\]/g;

/** Every wiki link in `text` (one line), with offsets shifted by `offset`. */
export function findLinks(text: string, offset = 0): WikiLink[] {
  const links: WikiLink[] = [];
  for (const match of text.matchAll(LINK)) {
    const [whole, id, title, label] = match;
    const from = offset + match.index;
    links.push({
      from,
      to: from + whole.length,
      byId: id !== undefined,
      target: id ?? title ?? "",
      label: (label ?? "").trim(),
    });
  }
  return links;
}

/** `title` without the characters that would break link markup. */
export function cleanTitle(title: string): string {
  return title.replace(/[[\]|\n]/g, "").trim();
}

/** The markup the editor writes for a link to page `id`. */
export function idLink(id: string): string {
  return `[[@${id}]]`;
}

/** The markup for a link by title, used for pages that do not exist yet. */
export function titleLink(title: string): string {
  return `[[${cleanTitle(title)}]]`;
}
