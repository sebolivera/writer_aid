import { EditorView, type Panel, type ViewPlugin, type ViewUpdate } from "@codemirror/view";
import type { LensLanguage } from "./analyze";
import { type LensView, lensTick } from "./plugin";

const NAMES = { en: "English", fr: "French" } as const;

function span(className: string, text: string): HTMLElement {
  const element = document.createElement("span");
  element.className = className;
  element.textContent = text;
  return element;
}

function jumpTo(view: EditorView, lens: LensView): void {
  const longest = lens.summary.longest;
  if (longest) {
    view.dispatch({
      selection: { anchor: longest.from, head: longest.to },
      effects: EditorView.scrollIntoView(longest.from, { y: "center" }),
    });
    view.focus();
  }
}

function render(dom: HTMLElement, view: EditorView, lens: LensView, setting: LensLanguage): void {
  const { language, summary } = lens;
  const guessed = setting === "auto" ? " (guessed)" : "";
  const parts: HTMLElement[] = [
    span("cm-wa-lens-title", `Edit lens · ${NAMES[language]}${guessed}`),
    span("cm-wa-repeat", "repeated"),
    span("cm-wa-filter", "filter word"),
    span("cm-wa-long", "long sentence"),
  ];
  if (summary.longest) {
    parts.push(span("cm-wa-lens-stat", `${summary.average} words per sentence`));
    const longest = document.createElement("button");
    longest.type = "button";
    longest.className = "cm-wa-lens-longest";
    longest.textContent = `longest: ${summary.longest.words}`;
    longest.setAttribute(
      "aria-label",
      `Select the longest sentence, ${summary.longest.words} words`,
    );
    longest.addEventListener("click", () => jumpTo(view, lens));
    parts.push(longest);
  }
  dom.replaceChildren(...parts);
}

/** A one-line summary under the text: language, legend, average and longest sentence. */
export function lensPanel(
  plugin: ViewPlugin<LensView>,
  setting: LensLanguage,
): (view: EditorView) => Panel {
  return (view) => {
    const dom = document.createElement("div");
    dom.className = "cm-wa-lens-panel";
    dom.setAttribute("aria-label", "Edit lens summary");
    const show = (target: EditorView): void => {
      const lens = target.plugin(plugin);
      if (lens) {
        render(dom, target, lens, setting);
      }
    };
    return {
      dom,
      mount: () => show(view),
      update(update: ViewUpdate) {
        if (update.transactions.some((tr) => tr.effects.some((e) => e.is(lensTick)))) {
          show(update.view);
        }
      },
    };
  };
}
