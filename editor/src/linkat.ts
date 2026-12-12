import { syntaxTree } from "@codemirror/language";
import type { EditorState } from "@codemirror/state";
import { findLinks } from "./links";
import { resolveName, type Titles } from "./titles";

type SyntaxNode = ReturnType<ReturnType<typeof syntaxTree>["resolveInner"]>;

/** A link at some offset: a page of this vault, or a web address. */
export type LinkTarget =
  | {
      kind: "page";
      /** The page id; null when no page has that title. */
      page: string | null;
      /** The markup as written, `[[…]]`. */
      text: string;
    }
  | { kind: "web"; url: string };

/** Addresses "Open link" may hand to the system browser or mail app. Never `file:` or `javascript:`. */
export function openable(url: string): boolean {
  return /^(https?:\/\/[^\s/?#]+|mailto:[^\s]+)/i.test(url);
}

function wikiLinkAt(state: EditorState, pos: number, titles: Titles): LinkTarget | null {
  const line = state.doc.lineAt(pos);
  const link = findLinks(line.text, line.from).find((at) => pos >= at.from && pos <= at.to);
  if (!link) {
    return null;
  }
  const page = link.byId
    ? titles.byId.has(link.target)
      ? link.target
      : null
    : (resolveName(titles, link.target)?.id ?? null);
  return { kind: "page", page, text: state.sliceDoc(link.from, link.to) };
}

function urlIn(state: EditorState, node: SyntaxNode | null): string | null {
  for (let at = node; at; at = at.parent) {
    if (at.name === "URL") {
      return state.sliceDoc(at.from, at.to);
    }
    if (at.name === "Link" || at.name === "Autolink" || at.name === "Image") {
      const url = at.getChild("URL");
      return url ? state.sliceDoc(url.from, url.to) : null;
    }
  }
  return null;
}

/** The link at `pos`: a `[[wiki link]]`, a Markdown link or a bare web address; else null. */
export function linkAt(state: EditorState, pos: number, titles: Titles): LinkTarget | null {
  const wiki = wikiLinkAt(state, pos, titles);
  if (wiki) {
    return wiki;
  }
  const tree = syntaxTree(state);
  const url = urlIn(state, tree.resolveInner(pos, 1)) ?? urlIn(state, tree.resolveInner(pos, -1));
  return url === null ? null : { kind: "web", url: url.trim() };
}
