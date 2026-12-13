import type { EditorView } from "@codemirror/view";
import { error, onSurfaceVariant, primary } from "./colors";
import { findLinks, type WikiLink } from "./links";
import { peekField } from "./peek";
import { emitFacet, titlesField } from "./state";
import type { TipContent } from "./tip/card";
import type { Tip, TipSource } from "./tip/state";
import { resolveName } from "./titles";

/** "character" → "Character", "story_note" → "Story note". */
export function kindName(kind: string): string {
  const words = kind.replace(/[_-]+/g, " ").trim();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

function wikiAt(view: EditorView, pos: number): WikiLink | null {
  const line = view.state.doc.lineAt(pos);
  return findLinks(line.text, line.from).find((link) => pos >= link.from && pos <= link.to) ?? null;
}

function nowhere(heading: string, body: string): TipContent {
  return { sections: [{ ink: error, heading, body: [body] }], actions: [] };
}

/** A linked page's card: title, kind, summary or first lines, Open; or why it cannot open. */
function pageCard(view: EditorView, page: string): TipContent {
  const known = view.state.field(titlesField).byId.get(page);
  const peek = view.state.field(peekField).get(page);
  if (peek?.trashed) {
    const body = "Restore it from the Trash to open it.";
    const section = {
      ink: onSurfaceVariant,
      heading: "In the trash",
      title: peek.title,
      body: [body],
    };
    return { sections: [section], actions: [] };
  }
  if (!known && !peek?.title) {
    return nowhere("Page not found", "This link points to a page that is not in this vault.");
  }
  const said = peek ? peek.summary || peek.excerpt || "Nothing written yet." : "";
  const open = (): void => view.state.facet(emitFacet)("open-link", page);
  const section = {
    ink: primary,
    heading: kindName(peek?.kind || known?.kind || "") || "Page",
    title: peek?.title || known?.title || "Untitled",
    body: said === "" ? [] : [said],
  };
  return { sections: [section], actions: [{ label: "Open", run: open }] };
}

function pageTip(link: WikiLink, page: string): Tip {
  return {
    from: link.from,
    to: link.to,
    key: `link:${link.from}:${page}`,
    render: (view) => pageCard(view, page),
    stale: (update) =>
      update.startState.field(peekField) !== update.state.field(peekField) ||
      update.startState.field(titlesField) !== update.state.field(titlesField),
    opened: (view) => view.state.facet(emitFacet)("peek", page),
  };
}

/** The peek card of a `[[link]]`: the app is asked for the page each time it opens. */
export const linkTips: TipSource = {
  name: "link",
  priority: 10,
  selector: ".cm-wa-pill, .cm-wa-link",
  at(view, pos, target) {
    const at = target?.classList.contains("cm-wa-pill") ? view.posAtDOM(target) : pos;
    const link = wikiAt(view, at);
    if (!link) {
      return null;
    }
    const page = link.byId
      ? link.target
      : (resolveName(view.state.field(titlesField), link.target)?.id ?? null);
    if (page !== null) {
      return pageTip(link, page);
    }
    return {
      from: link.from,
      to: link.to,
      key: `link:${link.from}:${link.target}`,
      render: () => nowhere("No such page", `Nothing is called “${link.target.trim()}” yet.`),
    };
  },
};
