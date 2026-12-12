import { EditorView, ViewPlugin } from "@codemirror/view";
import { type LinkTarget, linkAt, openable } from "./linkat";
import { emitFacet, titlesField } from "./state";

/** The open menu of each editor and the listener that closes it from outside. */
const open = new WeakMap<EditorView, { menu: HTMLElement; away: (event: Event) => void }>();

function close(view: EditorView): void {
  const shown = open.get(view);
  if (!shown) {
    return;
  }
  open.delete(view);
  shown.menu.remove();
  document.removeEventListener("pointerdown", shown.away, true);
  document.removeEventListener("keydown", shown.away, true);
  view.scrollDOM.removeEventListener("scroll", shown.away);
}

function copy(text: string): void {
  navigator.clipboard?.writeText(text).catch(() => undefined);
}

function actions(view: EditorView, link: LinkTarget): Array<[string, () => void]> {
  const emit = view.state.facet(emitFacet);
  const list: Array<[string, () => void]> = [];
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

function item(label: string, run: () => void): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "cm-wa-linkmenu-item";
  button.setAttribute("role", "menuitem");
  button.textContent = label;
  button.addEventListener("click", run);
  return button;
}

function show(view: EditorView, link: LinkTarget, x: number, y: number): void {
  close(view);
  const menu = document.createElement("div");
  menu.className = "cm-wa-linkmenu";
  menu.setAttribute("role", "menu");
  for (const [label, run] of actions(view, link)) {
    menu.append(
      item(label, () => {
        close(view);
        run();
      }),
    );
  }
  const box = view.dom.getBoundingClientRect();
  menu.style.left = `${Math.max(0, Math.min(x - box.left, box.width - 176))}px`;
  menu.style.top = `${y - box.top}px`;
  const away = (event: Event): void => {
    const inside = event.target instanceof Node && menu.contains(event.target);
    const escaped = event instanceof KeyboardEvent && event.key === "Escape";
    if (event.type === "scroll" || escaped || (event.type === "pointerdown" && !inside)) {
      close(view);
    }
  };
  open.set(view, { menu, away });
  view.dom.append(menu);
  document.addEventListener("pointerdown", away, true);
  document.addEventListener("keydown", away, true);
  view.scrollDOM.addEventListener("scroll", away);
}

function pillAt(target: EventTarget | null): LinkTarget | null {
  const pill = target instanceof Element ? target.closest(".cm-wa-pill") : null;
  const page = pill?.getAttribute("data-page");
  return page ? { kind: "page", page, text: `[[@${page}]]` } : null;
}

/**
 * Right-click (or long press) on a link: our own Open link / Copy link instead of the
 * WebView's items, which cannot work here. Elsewhere the WebView's menu stays.
 */
export const linkMenu = [
  EditorView.domEventHandlers({
    contextmenu(event, view) {
      const pos = view.posAtCoords({ x: event.clientX, y: event.clientY }, false);
      const link = pillAt(event.target) ?? linkAt(view.state, pos, view.state.field(titlesField));
      if (!link) {
        close(view);
        return false;
      }
      event.preventDefault();
      show(view, link, event.clientX, event.clientY);
      return true;
    },
  }),
  EditorView.updateListener.of((update) => {
    if (update.docChanged) {
      close(update.view);
    }
  }),
  ViewPlugin.define((view) => ({ destroy: () => close(view) })),
];
