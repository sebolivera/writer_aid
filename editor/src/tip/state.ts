import { Facet, StateEffect, StateField } from "@codemirror/state";
import {
  type EditorView,
  showTooltip,
  type Tooltip,
  type TooltipView,
  type ViewUpdate,
} from "@codemirror/view";
import { drawCard, type TipContent } from "./card";

/** An open card: what it explains and how to draw it. */
export interface Tip {
  from: number;
  to: number;
  /** The same key is the same card: pointing again does not redraw it. */
  key: string;
  /** Below the text instead of above it. */
  below?: boolean;
  render: (view: EditorView) => TipContent;
  /** Whether an update changes what the card shows (a link's peek arrived). */
  stale?: (update: ViewUpdate) => boolean;
  /** Runs once when the card appears. */
  opened?: (view: EditorView) => void;
}

/** Something that explains a spot of the text: spelling, reading marks, the lens, links. */
export interface TipSource {
  name: string;
  /** The highest one with a card wins: spelling 40, marks 30, lens 20, links 10. */
  priority: number;
  /** Elements that open this source's card when pointed at. */
  selector: string;
  /** The card at `pos`; `target` is the pointed element matching `selector`, if any. */
  at: (view: EditorView, pos: number, target: Element | null) => Tip | null;
}

/** The sources an editor has, from its extensions. */
export const tipSources = Facet.define<TipSource>();

/** Opens a card, or closes it with `null`. */
export const setTip = StateEffect.define<Tip | null>();

const tooltips = new WeakMap<Tip, Tooltip>();
const closing = new WeakMap<EditorView, ReturnType<typeof setTimeout>>();

/** Quiet time before a card closes once the pointer leaves it, in ms: time to reach it. */
const GRACE = 300;

/** Keeps the card open: the pointer is back on it or on its text. */
export function holdTip(view: EditorView): void {
  clearTimeout(closing.get(view));
  closing.delete(view);
}

/** Closes the card at once. */
export function closeTip(view: EditorView): void {
  holdTip(view);
  if (view.state.field(tipField, false)) {
    view.dispatch({ effects: setTip.of(null) });
  }
}

/** Closes the card after a moment, unless the pointer comes back to it. */
export function closeTipSoon(view: EditorView): void {
  if (!closing.has(view) && view.state.field(tipField, false)) {
    closing.set(
      view,
      setTimeout(() => closeTip(view), GRACE),
    );
  }
}

/** Opens `tip` unless the same card is open already. */
export function openTip(view: EditorView, tip: Tip): void {
  holdTip(view);
  if (view.state.field(tipField, false)?.key !== tip.key) {
    view.dispatch({ effects: setTip.of(tip) });
  }
}

function card(tip: Tip, view: EditorView): TooltipView {
  const dom = document.createElement("div");
  dom.className = "cm-wa-tip";
  dom.setAttribute("role", "tooltip");
  const draw = (): void => dom.replaceChildren(...drawCard(tip.render(view), () => closeTip(view)));
  draw();
  dom.addEventListener("mouseenter", () => holdTip(view));
  dom.addEventListener("mouseleave", () => closeTipSoon(view));
  return {
    dom,
    mount: () => tip.opened?.(view),
    update: (update) => {
      if (tip.stale?.(update)) {
        draw();
      }
    },
  };
}

function tooltipOf(tip: Tip): Tooltip {
  let shown = tooltips.get(tip);
  if (!shown) {
    shown = {
      pos: tip.from,
      end: tip.to,
      above: tip.below !== true,
      create: (view) => card(tip, view),
    };
    tooltips.set(tip, shown);
  }
  return shown;
}

/** The one open card of an editor; typing closes it. */
export const tipField = StateField.define<Tip | null>({
  create: () => null,
  update(tip, tr) {
    for (const effect of tr.effects) {
      if (effect.is(setTip)) {
        return effect.value;
      }
    }
    return tr.docChanged ? null : tip;
  },
  provide: (field) => showTooltip.from(field, (tip) => (tip ? tooltipOf(tip) : null)),
});
