import { isolateHistory } from "@codemirror/commands";
import { syntaxTree } from "@codemirror/language";
import type { ChangeSpec, EditorState, Extension } from "@codemirror/state";
import { EditorView, ViewPlugin, type ViewUpdate } from "@codemirror/view";
import { curlAll, smartType } from "./typography";

const android = typeof navigator === "object" && /Android\b/.test(navigator.userAgent);
const CODE = new Set(["InlineCode", "CodeText", "FencedCode", "CodeBlock", "CodeInfo", "URL"]);
const FIX_DELAY = 50;

function inCode(state: EditorState, pos: number): boolean {
  let node = syntaxTree(state).resolveInner(pos, -1);
  for (;;) {
    if (CODE.has(node.name)) {
      return true;
    }
    const parent = node.parent;
    if (!parent) {
      return false;
    }
    node = parent;
  }
}

function onInput(view: EditorView, from: number, to: number, text: string): boolean {
  const { state } = view;
  const { main } = state.selection;
  const composing = android ? view.composing : view.compositionStarted;
  if (composing || state.readOnly || state.selection.ranges.length > 1) {
    return false;
  }
  if (from !== main.from || to !== main.to) {
    return false;
  }
  const edit = smartType(state.sliceDoc(state.doc.lineAt(from).from, from), text);
  if (!edit || inCode(state, from)) {
    return false;
  }
  const end = from + text.length;
  view.dispatch({
    changes: { from, to, insert: text },
    selection: { anchor: end },
    userEvent: "input.type",
  });
  const start = from - edit.back;
  view.dispatch({
    changes: { from: start, to: end, insert: edit.insert },
    selection: { anchor: start + edit.insert.length },
    userEvent: "input.type",
    annotations: isolateHistory.of("full"),
    scrollIntoView: true,
  });
  return true;
}

interface Span {
  from: number;
  to: number;
}

function quoteFixes(state: EditorState, span: Span): ChangeSpec[] {
  const text = state.sliceDoc(span.from, span.to);
  const curled = curlAll(state.sliceDoc(Math.max(0, span.from - 1), span.from), text);
  const changes: ChangeSpec[] = [];
  for (let index = 0; index < text.length; index++) {
    const char = curled.charAt(index);
    const pos = span.from + index;
    if (char !== text.charAt(index) && !inCode(state, pos)) {
      changes.push({ from: pos, to: pos + 1, insert: char });
    }
  }
  return changes;
}

/** Curls quotes that an IME (such as Gboard) committed inside a word, once composing ends. */
class ComposeFixer {
  private readonly view: EditorView;
  private span: Span | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(view: EditorView) {
    this.view = view;
  }

  update(update: ViewUpdate): void {
    for (const tr of update.transactions) {
      if (this.span && tr.docChanged) {
        const { from, to } = this.span;
        this.span = { from: tr.changes.mapPos(from, -1), to: tr.changes.mapPos(to, 1) };
      }
      if (tr.isUserEvent("input.type.compose")) {
        tr.changes.iterChangedRanges((_fromA, _toA, from, to) => this.extend(from, to));
      }
    }
    if (this.span && !update.view.composing) {
      this.schedule();
    }
  }

  schedule(): void {
    clearTimeout(this.timer);
    this.timer = this.span ? setTimeout(() => this.fix(), FIX_DELAY) : undefined;
  }

  destroy(): void {
    clearTimeout(this.timer);
  }

  private extend(from: number, to: number): void {
    const span = this.span;
    this.span = span
      ? { from: Math.min(span.from, from), to: Math.max(span.to, to) }
      : { from, to };
  }

  private fix(): void {
    this.timer = undefined;
    const { span, view } = this;
    if (!span || view.composing) {
      return;
    }
    this.span = null;
    const changes = quoteFixes(view.state, span);
    if (changes.length > 0) {
      view.dispatch({ changes, userEvent: "input.type", annotations: isolateHistory.of("full") });
    }
  }
}

/** English smart typography: curly quotes, `--` to an em dash, `...` to an ellipsis. Undo reverts. */
export const smartTypography: Extension = [
  EditorView.inputHandler.of(onInput),
  ViewPlugin.fromClass(ComposeFixer, {
    eventObservers: {
      compositionend() {
        this.schedule();
      },
    },
  }),
];
