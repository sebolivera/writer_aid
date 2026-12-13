import type { Extension } from "@codemirror/state";
import { EditorView, tooltips, ViewPlugin, type ViewUpdate } from "@codemirror/view";
import { visibleSpace } from "./space";
import { closeTip, closeTipSoon, openTip, type Tip, tipField, tipSources } from "./state";
import { tipTheme } from "./style";

function byPriority(view: EditorView) {
  return [...view.state.facet(tipSources)].sort((a, b) => b.priority - a.priority);
}

/** The card for the element under the pointer: the first source whose marks it is on. */
function pointed(view: EditorView, event: MouseEvent): Tip | null {
  const target = event.target instanceof Element ? event.target : null;
  const pos = view.posAtCoords({ x: event.clientX, y: event.clientY });
  if (!target || pos === null) {
    return null;
  }
  for (const source of byPriority(view)) {
    const on = target.closest(source.selector);
    const tip = on && view.contentDOM.contains(on) ? source.at(view, pos, on) : null;
    if (tip) {
      return tip;
    }
  }
  return null;
}

/** The card at `pos` for the cursor, or for the source named `only`. */
export function tipAt(view: EditorView, pos: number, only?: string): Tip | null {
  for (const source of byPriority(view)) {
    const tip = only === undefined || source.name === only ? source.at(view, pos, null) : null;
    if (tip) {
      return tip;
    }
  }
  return null;
}

/** Opens the first card of the source `name` in the visible text; false while there is none. */
export function showFirstTip(view: EditorView, name: string): boolean {
  const source = view.state.facet(tipSources).find((candidate) => candidate.name === name);
  const on = source ? view.contentDOM.querySelector(source.selector) : null;
  if (!source || !on) {
    return false;
  }
  const inside = on.classList.contains("cm-wa-pill") ? 0 : 1;
  const tip = source.at(view, view.posAtDOM(on) + inside, on);
  if (tip) {
    openTip(view, tip);
  }
  return tip !== null;
}

function point(view: EditorView, event: MouseEvent): void {
  const tip = event.buttons === 0 ? pointed(view, event) : null;
  if (tip) {
    openTip(view, tip);
  } else {
    closeTipSoon(view);
  }
}

/** The cursor moved with the keys (not by typing or pointing): its card, if any. */
function followCursor(update: ViewUpdate): void {
  const moved = update.transactions.some(
    (tr) => tr.isUserEvent("select") && !tr.isUserEvent("select.pointer"),
  );
  const { main } = update.state.selection;
  if (!moved || update.docChanged || update.view.state !== update.state) {
    return;
  }
  const tip = main.empty ? tipAt(update.view, main.head) : null;
  if (tip) {
    openTip(update.view, tip);
  } else if (update.state.field(tipField)) {
    closeTip(update.view);
  }
}

const handlers = EditorView.domEventHandlers({
  mousemove: (event, view) => point(view, event),
  mouseout(event, view) {
    const to = event.relatedTarget;
    if (!(to instanceof Node && view.contentDOM.contains(to))) {
      closeTipSoon(view);
    }
  },
  click(event, view) {
    const tip = pointed(view, event);
    if (tip) {
      openTip(view, tip);
    }
  },
  contextmenu: (_event, view) => closeTip(view),
});

/** Escape closes an open card wherever the focus is, and goes no further. */
const escapeKey = ViewPlugin.define((view) => {
  const onKey = (event: KeyboardEvent): void => {
    if (event.key === "Escape" && view.state.field(tipField, false)) {
      event.preventDefault();
      event.stopPropagation();
      closeTip(view);
    }
  };
  document.addEventListener("keydown", onKey, true);
  return { destroy: () => document.removeEventListener("keydown", onKey, true) };
});

/**
 * One card at a time for everything the text can explain: it opens at once on the pointer
 * (stays while the pointer moves onto it), on a tap, or with the cursor in the range; Escape
 * or typing closes it.
 */
export function editorTips(): Extension {
  return [
    tipField,
    // In the body, outside the page's scrolling panes: no bar or pane edge clips a card.
    // Built at mount, as the bundle loads in the head, before there is a body.
    typeof document === "undefined" || !document.body
      ? []
      : tooltips({ parent: document.body, tooltipSpace: visibleSpace }),
    handlers,
    escapeKey,
    EditorView.updateListener.of((update) => {
      // Opening dispatches; never inside the update that caused it.
      queueMicrotask(() => followCursor(update));
    }),
    tipTheme,
  ];
}
