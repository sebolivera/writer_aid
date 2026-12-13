import { EditorView, ViewPlugin } from "@codemirror/view";
import { type LinkTarget, linkAt, openable } from "./linkat";
import { closeMenu, type MenuItem, showMenu } from "./menu";
import { acceptWord, type Misspelling, misspellingAt } from "./spell/plugin";
import { emitFacet, titlesField } from "./state";

function copy(text: string): void {
  navigator.clipboard?.writeText(text).catch(() => undefined);
}

function linkActions(view: EditorView, link: LinkTarget): MenuItem[] {
  const emit = view.state.facet(emitFacet);
  const list: MenuItem[] = [];
  if (link.kind === "page") {
    const page = link.page;
    if (page !== null) {
      list.push(["Open link", () => emit("open-link", page)]);
    }
    list.push(["Copy link", () => copy(link.text)]);
  } else {
    if (openable(link.url)) {
      list.push(["Open link", () => emit("open-url", link.url)]);
    }
    list.push(["Copy link", () => copy(link.url)]);
  }
  return list;
}

function spellActions(view: EditorView, word: Misspelling): MenuItem[] {
  const replace = (text: string): void => {
    view.dispatch({
      changes: { from: word.from, to: word.to, insert: text },
      selection: { anchor: word.from + text.length },
      userEvent: "input.spelling",
    });
    view.focus();
  };
  const list: MenuItem[] = word.suggestions.map((text) => [text, () => replace(text)]);
  if (list.length === 0) {
    list.push(["No suggestions", () => undefined]);
  }
  list.push([
    "Add to dictionary",
    () => {
      acceptWord(view, word.text);
      view.state.facet(emitFacet)("add-word", word.text);
    },
  ]);
  return list;
}

function pillAt(target: EventTarget | null): LinkTarget | null {
  const pill = target instanceof Element ? target.closest(".cm-wa-pill") : null;
  const page = pill?.getAttribute("data-page");
  return page ? { kind: "page", page, text: `[[@${page}]]` } : null;
}

/**
 * Right-click (or long press) on a link: our own Open link / Copy link instead of the
 * WebView's items, which cannot work here. On a misspelled word: suggestions and Add to
 * dictionary. Elsewhere the WebView's menu stays.
 */
export const linkMenu = [
  EditorView.domEventHandlers({
    contextmenu(event, view) {
      const pos = view.posAtCoords({ x: event.clientX, y: event.clientY }, false);
      const link = pillAt(event.target) ?? linkAt(view.state, pos, view.state.field(titlesField));
      const word = link ? null : misspellingAt(view, pos);
      if (!link && !word) {
        closeMenu(view);
        return false;
      }
      event.preventDefault();
      if (link) {
        showMenu(view, linkActions(view, link), event.clientX, event.clientY);
      } else if (word) {
        const items = spellActions(view, word);
        showMenu(view, items, event.clientX, event.clientY, items.length - 1);
      }
      return true;
    },
  }),
  EditorView.updateListener.of((update) => {
    if (update.docChanged) {
      closeMenu(update.view);
    }
  }),
  ViewPlugin.define((view) => ({ destroy: () => closeMenu(view) })),
];
