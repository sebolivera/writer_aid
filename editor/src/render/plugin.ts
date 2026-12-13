import { syntaxTree } from "@codemirror/language";
import { type Range, RangeSet } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  ViewPlugin,
  type ViewUpdate,
} from "@codemirror/view";
import { onSurfaceVariant, outlineVariant, primary } from "../colors";
import { findRendering } from "./find";

const hide = Decoration.replace({});
const quoteLine = Decoration.line({ class: "cm-wa-quote" });
const linkText = Decoration.mark({ class: "cm-wa-mdlink" });

function build(view: EditorView): DecorationSet {
  const ranges: Array<Range<Decoration>> = [];
  for (const visible of view.visibleRanges) {
    const found = findRendering(view.state, visible.from, visible.to, view.hasFocus);
    for (const [from, to] of found.hidden) {
      if (to > from) {
        ranges.push(hide.range(from, to));
      }
    }
    for (const at of found.quoteLines) {
      ranges.push(quoteLine.range(at));
    }
    for (const [from, to] of found.linkTexts) {
      ranges.push(linkText.range(from, to));
    }
  }
  return RangeSet.of(ranges, true);
}

const renderPlugin = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;

    constructor(view: EditorView) {
      this.decorations = build(view);
    }

    update(update: ViewUpdate): void {
      const reparsed = syntaxTree(update.startState) !== syntaxTree(update.state);
      const moved = update.selectionSet || update.focusChanged;
      if (update.docChanged || update.viewportChanged || moved || reparsed) {
        this.decorations = build(update.view);
      }
    }
  },
  { decorations: (plugin) => plugin.decorations },
);

const renderTheme = EditorView.theme({
  ".cm-line.cm-wa-quote": {
    borderLeft: `3px solid ${outlineVariant}`,
    paddingLeft: "0.9em",
    color: onSurfaceVariant,
  },
  ".cm-wa-mdlink": { color: primary, textDecoration: "underline", textUnderlineOffset: "0.2em" },
});

/**
 * Rendered Markdown (live preview): `*`, `_`, `**`, `~~`, `#`, `>` and link brackets are
 * hidden except on the lines a selection touches while focused. Decorations only: the text
 * stays as written, and other layers (pills, rules, lens, spelling, marks) stack on top.
 */
export const renderedMarkdown = [renderPlugin, renderTheme];
