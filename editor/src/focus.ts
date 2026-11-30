import { EditorState, type Extension, type Range } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  ViewPlugin,
  type ViewUpdate,
} from "@codemirror/view";

const current = Decoration.line({ class: "cm-wa-current" });

function currentLines(view: EditorView): DecorationSet {
  const { doc, selection } = view.state;
  const first = doc.lineAt(Math.max(selection.main.from, view.viewport.from)).number;
  const last = doc.lineAt(Math.min(selection.main.to, view.viewport.to)).number;
  const lines: Range<Decoration>[] = [];
  for (let number = first; number <= last; number++) {
    lines.push(current.range(doc.line(number).from));
  }
  return Decoration.set(lines);
}

const focusPlugin = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;

    constructor(view: EditorView) {
      this.decorations = currentLines(view);
    }

    update(update: ViewUpdate): void {
      if (update.docChanged || update.selectionSet || update.viewportChanged) {
        this.decorations = currentLines(update.view);
      }
    }
  },
  { decorations: (plugin) => plugin.decorations },
);

/** Dims every paragraph (one line of text) except the ones holding the selection. */
export const focusMode: Extension = [
  EditorView.editorAttributes.of({ class: "cm-wa-focus" }),
  focusPlugin,
];

/** Keeps the cursor's line in the middle of the editor while writing. */
export const typewriter: Extension = [
  EditorView.editorAttributes.of({ class: "cm-wa-typewriter" }),
  EditorState.transactionExtender.of((tr) => {
    if (!(tr.docChanged || tr.selection) || tr.isUserEvent("select.pointer")) {
      return null;
    }
    return { effects: EditorView.scrollIntoView(tr.newSelection.main.head, { y: "center" }) };
  }),
];
