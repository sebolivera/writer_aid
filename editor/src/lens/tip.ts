import { StateEffect, StateField } from "@codemirror/state";
import { showTooltip, type Tooltip } from "@codemirror/view";
import type { Found } from "./explain";

/** Shows the lens card for what was found (`null` closes it). */
export const setLensTip = StateEffect.define<Found | null>();

function card(found: Found): HTMLElement {
  const dom = document.createElement("div");
  dom.className = "cm-wa-lens-tip";
  dom.setAttribute("role", "tooltip");
  for (const issue of found.issues) {
    const item = document.createElement("p");
    item.className = "cm-wa-lens-tip-item";
    const title = document.createElement("span");
    title.className = `cm-wa-lens-tip-title cm-wa-lens-tip-${issue.kind}`;
    title.textContent = issue.title;
    const detail = document.createElement("span");
    detail.className = "cm-wa-lens-tip-detail";
    detail.textContent = issue.detail;
    item.append(title, detail);
    dom.append(item);
  }
  return dom;
}

function tooltip(found: Found): Tooltip {
  return {
    pos: found.from,
    end: found.to,
    above: found.below !== true,
    create: () => ({ dom: card(found) }),
  };
}

/**
 * The open lens card: set by pointing at or tapping a mark, closed by typing, moving the
 * cursor with the keys, Escape or leaving the marks.
 */
export const lensTip = StateField.define<{ found: Found; tip: Tooltip } | null>({
  create: () => null,
  update(open, tr) {
    for (const effect of tr.effects) {
      if (effect.is(setLensTip)) {
        return effect.value ? { found: effect.value, tip: tooltip(effect.value) } : null;
      }
    }
    if (tr.docChanged || (tr.selection && !tr.isUserEvent("select.pointer"))) {
      return null;
    }
    return open;
  },
  provide: (field) => showTooltip.from(field, (open) => open?.tip ?? null),
});
