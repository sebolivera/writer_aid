import { syntaxTree } from "@codemirror/language";
import { type EditorState, RangeSetBuilder } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  type EditorView,
  ViewPlugin,
  type ViewUpdate,
  WidgetType,
} from "@codemirror/view";
import { findRules } from "./rules";

/** A drawn line in place of the rule's characters. */
class RuleWidget extends WidgetType {
  override eq(): boolean {
    return true;
  }

  override toDOM(): HTMLElement {
    const rule = document.createElement("span");
    rule.className = "cm-wa-hr";
    rule.setAttribute("role", "separator");
    return rule;
  }
}

const drawn = Decoration.replace({ widget: new RuleWidget() });
const ruleLine = Decoration.line({ class: "cm-wa-hr-line" });

function onLine(state: EditorState, from: number, to: number): boolean {
  return state.selection.ranges.some((range) => range.from <= to && range.to >= from);
}

function build(view: EditorView): DecorationSet {
  const { state } = view;
  const builder = new RangeSetBuilder<Decoration>();
  let last = -1;
  for (const range of view.visibleRanges) {
    for (const [from, to] of findRules(state, range.from, range.to)) {
      if (from <= last) {
        continue;
      }
      last = from;
      const line = state.doc.lineAt(from);
      builder.add(line.from, line.from, ruleLine);
      if (!onLine(state, line.from, line.to)) {
        builder.add(from, to, drawn);
      }
    }
  }
  return builder.finish();
}

/**
 * Horizontal rules (`---`, `***`, `___` alone on a line) drawn as a line. The text stays as
 * written and shows while the cursor is on that line.
 */
export const horizontalRules = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;

    constructor(view: EditorView) {
      this.decorations = build(view);
    }

    update(update: ViewUpdate): void {
      const reparsed = syntaxTree(update.startState) !== syntaxTree(update.state);
      if (update.docChanged || update.viewportChanged || update.selectionSet || reparsed) {
        this.decorations = build(update.view);
      }
    }
  },
  { decorations: (plugin) => plugin.decorations },
);
