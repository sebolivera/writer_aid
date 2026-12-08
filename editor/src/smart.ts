import { isolateHistory } from "@codemirror/commands";
import { syntaxTree } from "@codemirror/language";
import type { ChangeSpec, EditorState, Extension, TransactionSpec } from "@codemirror/state";
import { EditorView, ViewPlugin, type ViewUpdate } from "@codemirror/view";
import { curlApostrophes, frenchType } from "./french";
import { curlAll, type SmartEdit, smartType } from "./typography";

/** Smart typography for one language: what typing does, and how IME words are fixed. */
interface Language {
  type: (line: string, typed: string) => SmartEdit | null;
  curl: (prev: string, text: string) => string;
}

const ENGLISH: Language = { type: smartType, curl: curlAll };
const FRENCH: Language = { type: frenchType, curl: (_prev, text) => curlApostrophes(text) };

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

/**
 * The two transactions for typing `text` over `from`–`to` with `edit` applied: the typed text,
 * then the substitution in its own undo step, so one undo leaves what was typed.
 */
export function typedSpecs(
  from: number,
  to: number,
  text: string,
  edit: SmartEdit,
): [TransactionSpec, TransactionSpec] {
  const end = from + text.length;
  const start = from - edit.back;
  return [
    { changes: { from, to, insert: text }, selection: { anchor: end }, userEvent: "input.type" },
    {
      changes: { from: start, to: end, insert: edit.insert },
      selection: { anchor: start + edit.insert.length },
      userEvent: "input.type",
      annotations: isolateHistory.of("full"),
      scrollIntoView: true,
    },
  ];
}

function onInput(
  language: Language,
  view: EditorView,
  from: number,
  to: number,
  text: string,
): boolean {
  const { state } = view;
  const { main } = state.selection;
  const composing = android ? view.composing : view.compositionStarted;
  if (composing || state.readOnly || state.selection.ranges.length > 1) {
    return false;
  }
  if (from !== main.from || to !== main.to) {
    return false;
  }
  const edit = language.type(state.sliceDoc(state.doc.lineAt(from).from, from), text);
  if (!edit || inCode(state, from)) {
    return false;
  }
  const [typed, substituted] = typedSpecs(from, to, text, edit);
  view.dispatch(typed);
  view.dispatch(substituted);
  return true;
}

interface Span {
  from: number;
  to: number;
}

function quoteFixes(language: Language, state: EditorState, span: Span): ChangeSpec[] {
  const text = state.sliceDoc(span.from, span.to);
  const curled = language.curl(state.sliceDoc(Math.max(0, span.from - 1), span.from), text);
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
  private readonly language: Language;
  private readonly view: EditorView;
  private span: Span | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(view: EditorView, language: Language) {
    this.view = view;
    this.language = language;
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
    const changes = quoteFixes(this.language, view.state, span);
    if (changes.length > 0) {
      view.dispatch({ changes, userEvent: "input.type", annotations: isolateHistory.of("full") });
    }
  }
}

function smartFor(language: Language): Extension {
  return [
    EditorView.inputHandler.of((view, from, to, text) => onInput(language, view, from, to, text)),
    ViewPlugin.define((view) => new ComposeFixer(view, language), {
      eventObservers: {
        compositionend() {
          this.schedule();
        },
      },
    }),
  ];
}

/** English smart typography: curly quotes, `--` to an em dash, `...` to an ellipsis. Undo reverts. */
export const smartTypography: Extension = smartFor(ENGLISH);

/** French smart typography (`frenchType`): guillemets, no-break spaces, `’`. Undo reverts. */
export const frenchTypography: Extension = smartFor(FRENCH);
