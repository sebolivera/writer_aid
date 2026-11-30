import { startCompletion } from "@codemirror/autocomplete";
import { redo, undo } from "@codemirror/commands";
import { EditorSelection, type EditorState } from "@codemirror/state";
import type { EditorView, KeyBinding } from "@codemirror/view";
import { cleanTitle } from "./links";

type Command = (view: EditorView) => boolean;

const SCENE_BREAK = "* * *";
const WORD = /[\p{L}\p{N}]/u;

function insertText(text: string): Command {
  return (view) => {
    view.dispatch(view.state.replaceSelection(text), { scrollIntoView: true, userEvent: "input" });
    return true;
  };
}

function wrapQuotes(view: EditorView): boolean {
  const spec = view.state.changeByRange((range) => ({
    changes: [
      { from: range.from, insert: "“" },
      { from: range.to, insert: "”" },
    ],
    range: EditorSelection.range(range.anchor + 1, range.head + 1),
  }));
  view.dispatch(spec, { scrollIntoView: true, userEvent: "input" });
  return true;
}

function starRun(state: EditorState, pos: number, step: -1 | 1): number {
  let count = 0;
  while (count < 3) {
    const at = step < 0 ? pos - count - 1 : pos + count;
    if (at < 0 || state.sliceDoc(at, at + 1) !== "*") {
      break;
    }
    count++;
  }
  return count;
}

function toggleMark(mark: "*" | "**"): Command {
  return (view) => {
    const { state } = view;
    const size = mark.length;
    const spec = state.changeByRange((range) => {
      const run = Math.min(starRun(state, range.from, -1), starRun(state, range.to, 1));
      if (size === 1 ? run % 2 === 1 : run >= 2) {
        return {
          changes: [
            { from: range.from - size, to: range.from },
            { from: range.to, to: range.to + size },
          ],
          range: EditorSelection.range(range.anchor - size, range.head - size),
        };
      }
      return {
        changes: [
          { from: range.from, insert: mark },
          { from: range.to, insert: mark },
        ],
        range: EditorSelection.range(range.anchor + size, range.head + size),
      };
    });
    view.dispatch(spec, { scrollIntoView: true, userEvent: "input" });
    return true;
  };
}

function insertTk(view: EditorView): boolean {
  const { state } = view;
  const { from, to } = state.selection.main;
  const before = WORD.test(state.sliceDoc(Math.max(0, from - 1), from)) ? " " : "";
  const after = WORD.test(state.sliceDoc(to, to + 1)) ? " " : "";
  return insertText(`${before}TK${after}`)(view);
}

function startLink(view: EditorView): boolean {
  const { from, to } = view.state.selection.main;
  const text = `[[${cleanTitle(view.state.sliceDoc(from, to))}`;
  view.dispatch({
    changes: { from, to, insert: text },
    selection: { anchor: from + text.length },
    scrollIntoView: true,
    userEvent: "input.type",
  });
  view.focus();
  startCompletion(view);
  return true;
}

function cycleHeading(view: EditorView): boolean {
  const { state } = view;
  const head = state.selection.main.head;
  const line = state.doc.lineAt(head);
  const prefix = /^(#{1,6})[ \t]+/.exec(line.text);
  const level = prefix?.[1]?.length ?? 0;
  const removed = prefix?.[0].length ?? 0;
  const insert = level >= 3 ? "" : `${"#".repeat(level + 1)} `;
  view.dispatch({
    changes: { from: line.from, to: line.from + removed, insert },
    selection: { anchor: Math.max(line.from + insert.length, head + insert.length - removed) },
    scrollIntoView: true,
    userEvent: "input",
  });
  return true;
}

function newlinesAtEnd(text: string): number {
  return text.length - text.replace(/\n+$/, "").length;
}

function newlinesAtStart(text: string): number {
  return text.length - text.replace(/^\n+/, "").length;
}

function sceneBreak(view: EditorView): boolean {
  const { state } = view;
  const { from, to } = state.selection.main;
  const before = state.sliceDoc(Math.max(0, from - 2), from);
  const after = state.sliceDoc(to, to + 2);
  const lead = from === 0 ? "" : "\n\n".slice(newlinesAtEnd(before));
  const insert = `${lead}${SCENE_BREAK}${"\n\n".slice(newlinesAtStart(after))}`;
  view.dispatch({
    changes: { from, to, insert },
    selection: { anchor: from + insert.length + newlinesAtStart(after) },
    scrollIntoView: true,
    userEvent: "input",
  });
  return true;
}

const COMMANDS = new Map<string, Command>([
  ["undo", undo],
  ["redo", redo],
  ["emDash", insertText("—")],
  ["quotes", wrapQuotes],
  ["italic", toggleMark("*")],
  ["bold", toggleMark("**")],
  ["tk", insertTk],
  ["link", startLink],
  ["heading", cycleHeading],
  ["sceneBreak", sceneBreak],
]);

/** Runs a named editing command (thumb bar); false when the name is unknown or nothing changed. */
export function runCommand(view: EditorView, name: string): boolean {
  const command = COMMANDS.get(name);
  return command ? command(view) : false;
}

/** Keyboard shortcuts: Mod-i italic, Mod-b bold, Mod-k link. */
export const formatKeys: readonly KeyBinding[] = [
  { key: "Mod-i", run: toggleMark("*") },
  { key: "Mod-b", run: toggleMark("**") },
  { key: "Mod-k", run: startLink },
];
