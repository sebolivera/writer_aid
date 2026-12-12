import type { EditorView } from "@codemirror/view";

/** One entry of the editor's own context menu: its label and what it does. */
export type MenuItem = [label: string, run: () => void];

/** The open menu of each editor and the listener that closes it from outside. */
const open = new WeakMap<EditorView, { menu: HTMLElement; away: (event: Event) => void }>();

/** Closes the editor's context menu, if open. */
export function closeMenu(view: EditorView): void {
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

function item(label: string, run: () => void, quiet: boolean): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = quiet ? "cm-wa-linkmenu-item cm-wa-menu-quiet" : "cm-wa-linkmenu-item";
  button.setAttribute("role", "menuitem");
  button.textContent = label;
  button.addEventListener("click", run);
  return button;
}

/**
 * Shows `items` at the pointer (`x`, `y`); a scroll, Escape or a tap elsewhere closes it.
 * Items after the first `quietFrom` are drawn as secondary actions.
 */
export function showMenu(
  view: EditorView,
  items: readonly MenuItem[],
  x: number,
  y: number,
  quietFrom = items.length,
): void {
  closeMenu(view);
  const menu = document.createElement("div");
  menu.className = "cm-wa-linkmenu";
  menu.setAttribute("role", "menu");
  items.forEach(([label, run], index) => {
    const action = (): void => {
      closeMenu(view);
      run();
    };
    menu.append(item(label, action, index >= quietFrom));
  });
  const box = view.dom.getBoundingClientRect();
  menu.style.left = `${Math.max(0, Math.min(x - box.left, box.width - 176))}px`;
  menu.style.top = `${y - box.top}px`;
  const away = (event: Event): void => {
    const inside = event.target instanceof Node && menu.contains(event.target);
    const escaped = event instanceof KeyboardEvent && event.key === "Escape";
    if (event.type === "scroll" || escaped || (event.type === "pointerdown" && !inside)) {
      closeMenu(view);
    }
  };
  open.set(view, { menu, away });
  view.dom.append(menu);
  document.addEventListener("pointerdown", away, true);
  document.addEventListener("keydown", away, true);
  view.scrollDOM.addEventListener("scroll", away);
}
