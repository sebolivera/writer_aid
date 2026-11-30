import {
  autocompletion,
  type Completion,
  type CompletionContext,
  type CompletionResult,
  pickedCompletion,
} from "@codemirror/autocomplete";
import type { EditorView } from "@codemirror/view";
import { fold, fuzzyMatch, type Match } from "./fuzzy";
import { cleanTitle, idLink, titleLink } from "./links";
import { emitFacet, titlesField } from "./state";
import type { PageName, Titles } from "./titles";

const MAX_OPTIONS = 40;
const OPEN_LINK = /\[\[[^[\]|\n]{0,80}/;
const CREATE = "wa-create";

interface Scored {
  name: PageName;
  match: Match;
}

function bestNames(titles: Titles, query: string): Scored[] {
  const best = new Map<string, Scored>();
  for (const name of titles.names) {
    const match = fuzzyMatch(query, name.folded);
    const seen = best.get(name.page.id);
    if (match && (!seen || match.score > seen.match.score)) {
      best.set(name.page.id, { name, match });
    }
  }
  return [...best.values()]
    .sort((a, b) => b.match.score - a.match.score || a.name.rank - b.name.rank)
    .slice(0, MAX_OPTIONS);
}

function insertLink(
  view: EditorView,
  picked: Completion,
  from: number,
  to: number,
  markup: string,
) {
  const end = view.state.sliceDoc(to, to + 2) === "]]" ? to + 2 : to;
  view.dispatch({
    changes: { from, to: end, insert: markup },
    selection: { anchor: from + markup.length },
    annotations: pickedCompletion.of(picked),
    userEvent: "input.complete",
    scrollIntoView: true,
  });
}

function pageOption({ name }: Scored): Completion {
  return {
    label: name.text,
    detail: name.alias ? `→ ${name.page.title}` : name.page.kind,
    apply: (view, picked, from, to) => insertLink(view, picked, from, to, idLink(name.page.id)),
  };
}

function createOption(titles: Titles, typed: string): Completion[] {
  const title = cleanTitle(typed);
  if (title === "" || titles.byName.has(fold(title))) {
    return [];
  }
  const apply = (view: EditorView, picked: Completion, from: number, to: number): void => {
    insertLink(view, picked, from, to, titleLink(title));
    view.state.facet(emitFacet)("create-link", title);
  };
  return [{ label: `Create “${title}”`, type: CREATE, apply }];
}

/** Suggests pages by title or alias after `[[`, then offers to create the typed title. */
function linkSource(context: CompletionContext): CompletionResult | null {
  const open = context.matchBefore(OPEN_LINK);
  if (!open) {
    return null;
  }
  const typed = open.text.slice(2);
  const titles = context.state.field(titlesField);
  const ranges = new Map<Completion, readonly number[]>();
  const pages = bestNames(titles, fold(typed).trim()).map((scored) => {
    const option = pageOption(scored);
    ranges.set(option, scored.match.ranges);
    return option;
  });
  return {
    from: open.from,
    options: [...pages, ...createOption(titles, typed)],
    filter: false,
    getMatch: (option) => ranges.get(option) ?? [],
  };
}

/** The `[[` link picker, with touch-sized rows. */
export const linkCompletion = autocompletion({
  override: [linkSource],
  icons: false,
  maxRenderedOptions: MAX_OPTIONS + 1,
  optionClass: (option) => (option.type === CREATE ? "cm-wa-create" : ""),
});
