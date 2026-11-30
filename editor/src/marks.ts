import { type EditorState, StateField, type Transaction } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  MatchDecorator,
  ViewPlugin,
  type ViewUpdate,
} from "@codemirror/view";
import { findComments, TK_PATTERN } from "./markers";

const tkMark = Decoration.mark({ class: "cm-wa-tk" });
const commentMark = Decoration.mark({ class: "cm-wa-comment" });

const tkMatcher = new MatchDecorator({
  regexp: TK_PATTERN,
  decorate: (add, from, to, match) => add(from + (match[1] ?? "").length, to, tkMark),
});

const tkPlugin = ViewPlugin.fromClass(
  class {
    decorations: DecorationSet;

    constructor(view: EditorView) {
      this.decorations = tkMatcher.createDeco(view);
    }

    update(update: ViewUpdate): void {
      this.decorations = tkMatcher.updateDeco(update, this.decorations);
    }
  },
  { decorations: (plugin) => plugin.decorations },
);

function scan(state: EditorState): DecorationSet {
  const ranges = findComments(state.doc.toString());
  return Decoration.set(ranges.map(([from, to]) => commentMark.range(from, to)));
}

function endsAt(set: DecorationSet, pos: number): boolean {
  let found = false;
  set.between(pos, pos, (_from, to) => {
    found ||= to === pos;
  });
  return found;
}

function needsScan(tr: Transaction, comments: DecorationSet): boolean {
  let touched = endsAt(comments, tr.startState.doc.length);
  tr.changes.iterChangedRanges((fromA, toA, fromB, toB) => {
    const removed = tr.startState.sliceDoc(Math.max(0, fromA - 1), toA + 1);
    const added = tr.state.sliceDoc(Math.max(0, fromB - 1), toB + 1);
    touched ||= removed.includes("%") || added.includes("%");
  });
  return touched;
}

const commentField = StateField.define<DecorationSet>({
  create: scan,
  update(comments, tr) {
    if (!tr.docChanged) {
      return comments;
    }
    return needsScan(tr, comments) ? scan(tr.state) : comments.map(tr.changes);
  },
  provide: (field) => EditorView.decorations.from(field),
});

/** Loose ends: `TK` highlighted, `%%comments%%` dimmed (comments may span lines). */
export const markers = [tkPlugin, commentField];
