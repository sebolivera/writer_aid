import { type EditorState, type Line, Prec, RangeSetBuilder } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  type EditorView,
  keymap,
  ViewPlugin,
  type ViewUpdate,
  WidgetType,
} from "@codemirror/view";
import { findLinks, type WikiLink } from "./links";
import { emitFacet, titlesField } from "./state";
import { resolveName, type Titles } from "./titles";

/** A link shown as a tappable pill with the page's current title. */
class PillWidget extends WidgetType {
  readonly text: string;
  readonly page: string;
  readonly missing: boolean;

  constructor(text: string, page: string, missing: boolean) {
    super();
    this.text = text;
    this.page = page;
    this.missing = missing;
  }

  override eq(other: PillWidget): boolean {
    return other.text === this.text && other.page === this.page && other.missing === this.missing;
  }

  override toDOM(): HTMLElement {
    const pill = document.createElement("span");
    pill.className = this.missing ? "cm-wa-pill cm-wa-missing" : "cm-wa-pill";
    pill.textContent = this.text;
    pill.setAttribute("role", "link");
    pill.setAttribute("data-page", this.page);
    if (this.missing) {
      pill.setAttribute("title", "Page not found");
    }
    return pill;
  }

  override ignoreEvent(): boolean {
    return false;
  }
}

const rawLink = Decoration.mark({ class: "cm-wa-link" });

function pillFor(link: WikiLink, titles: Titles): PillWidget | null {
  if (link.byId) {
    const page = titles.byId.get(link.target);
    const title = page ? page.title || "Untitled" : "missing";
    return new PillWidget(link.label || title, link.target, page === undefined);
  }
  const page = resolveName(titles, link.target);
  return page ? new PillWidget(link.label || link.target.trim(), page.id, false) : null;
}

function cursorInside(state: EditorState, link: WikiLink): boolean {
  const inside = (pos: number): boolean => pos > link.from && pos < link.to;
  return state.selection.ranges.some((range) => inside(range.head) || inside(range.anchor));
}

interface Span {
  from: number;
  to: number;
}

interface Pills {
  decorations: DecorationSet;
  /** Ranges currently shown as pills. */
  spans: Span[];
}

type Builder = RangeSetBuilder<Decoration>;

function decorateLine(state: EditorState, line: Line, builder: Builder, spans: Span[]): void {
  const titles = state.field(titlesField);
  for (const link of findLinks(line.text, line.from)) {
    const pill = cursorInside(state, link) ? null : pillFor(link, titles);
    builder.add(link.from, link.to, pill ? Decoration.replace({ widget: pill }) : rawLink);
    if (pill) {
      spans.push({ from: link.from, to: link.to });
    }
  }
}

function buildPills(view: EditorView): Pills {
  const { state } = view;
  const builder: Builder = new RangeSetBuilder<Decoration>();
  const spans: Span[] = [];
  let next = 0;
  for (const visible of view.visibleRanges) {
    for (let pos = Math.max(visible.from, next); pos <= visible.to; pos = next) {
      const line = state.doc.lineAt(pos);
      decorateLine(state, line, builder, spans);
      next = line.to + 1;
    }
  }
  return { decorations: builder.finish(), spans };
}

function pageAt(event: Event): string | null {
  const target = event.target;
  if (!(target instanceof Element)) {
    return null;
  }
  return target.closest(".cm-wa-pill")?.getAttribute("data-page") ?? null;
}

/** A press that started on a pill; scrolling cancels it. */
interface Press {
  pointer: number;
  page: string;
}

const pillPlugin = ViewPlugin.fromClass(
  class {
    pills: Pills;
    press: Press | null = null;

    constructor(view: EditorView) {
      this.pills = buildPills(view);
    }

    update(update: ViewUpdate): void {
      const titlesChanged =
        update.startState.field(titlesField) !== update.state.field(titlesField);
      if (update.docChanged || update.viewportChanged || update.selectionSet || titlesChanged) {
        this.pills = buildPills(update.view);
      }
    }

    release(event: PointerEvent, view: EditorView): boolean {
      const page = pageAt(event);
      const press = this.press;
      this.press = null;
      if (page === null || press?.pointer !== event.pointerId || press.page !== page) {
        return false;
      }
      view.state.facet(emitFacet)("open-link", page);
      return true;
    }
  },
  {
    decorations: (plugin) => plugin.pills.decorations,
    eventHandlers: {
      pointerdown(event) {
        const page = pageAt(event);
        const primary = event.button === 0;
        this.press = page === null || !primary ? null : { pointer: event.pointerId, page };
        return false;
      },
      pointerup(event, view) {
        return this.release(event, view);
      },
      pointercancel() {
        this.press = null;
        return false;
      },
      mousedown(event) {
        if (pageAt(event) === null) {
          return false;
        }
        event.preventDefault();
        return true;
      },
      click: (event) => pageAt(event) !== null,
    },
  },
);

function deletePill(forward: boolean) {
  return (view: EditorView): boolean => {
    const { selection } = view.state;
    const head = selection.main.head;
    if (selection.ranges.length > 1 || !selection.main.empty) {
      return false;
    }
    const spans = view.plugin(pillPlugin)?.pills.spans ?? [];
    const span = spans.find((candidate) => (forward ? candidate.from : candidate.to) === head);
    if (!span) {
      return false;
    }
    const userEvent = forward ? "delete.forward" : "delete.backward";
    view.dispatch({ changes: span, userEvent, scrollIntoView: true });
    return true;
  };
}

/** Wiki links as pills: tap opens the page, a cursor inside shows the markup, Backspace deletes. */
export const pills = [
  pillPlugin,
  Prec.high(
    keymap.of([
      { key: "Backspace", run: deletePill(false) },
      { key: "Delete", run: deletePill(true) },
    ]),
  ),
];
