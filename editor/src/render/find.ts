import { syntaxTree } from "@codemirror/language";
import type { EditorState } from "@codemirror/state";
import { findLinks } from "../links";

/** What rendered Markdown does to a document range. */
export interface Rendering {
  /** `[from, to)` of markup to hide, sorted and never overlapping. */
  hidden: Array<[number, number]>;
  /** Start offset of each line inside a block quote. */
  quoteLines: number[];
  /** `[from, to)` of each Markdown link's visible text. */
  linkTexts: Array<[number, number]>;
}

/** Marks hidden with the space after them: `#`, `>`. */
const LINE_MARKS = new Set(["HeaderMark", "QuoteMark"]);
/** Marks hidden alone: `*`, `_`, `**`, `~~`. */
const INLINE_MARKS = new Set(["EmphasisMark", "StrikethroughMark"]);

/** Lines touched by a selection range, as `[firstLineStart, lastLineEnd]` pairs. */
function activeSpans(state: EditorState): Array<[number, number]> {
  return state.selection.ranges.map((range) => [
    state.doc.lineAt(range.from).from,
    state.doc.lineAt(range.to).to,
  ]);
}

function wikiSpans(state: EditorState, from: number, to: number): Array<[number, number]> {
  const spans: Array<[number, number]> = [];
  for (let pos = from; pos <= to; ) {
    const line = state.doc.lineAt(pos);
    for (const link of findLinks(line.text, line.from)) {
      spans.push([link.from, link.to]);
    }
    pos = line.to + 1;
  }
  return spans;
}

function touches(spans: Array<[number, number]>, from: number, to: number): boolean {
  return spans.some(([a, b]) => from <= b && to >= a);
}

/** The `[from, to)` a line mark hides: the mark, and one space or tab after it. */
function withSpace(state: EditorState, from: number, to: number): [number, number] {
  const next = state.sliceDoc(to, to + 1);
  return [from, next === " " || next === "\t" ? to + 1 : to];
}

/** The parts of a `[text](url)` or `[text][ref]` link to hide, and its text. */
function linkParts(
  marks: Array<[number, number]>,
  end: number,
): { hide: Array<[number, number]>; text: [number, number] } | null {
  const [open, close] = marks;
  if (!open || !close || close[0] <= open[1]) {
    return null;
  }
  return {
    hide: [
      [open[0], open[1]],
      [close[0], end],
    ],
    text: [open[1], close[0]],
  };
}

type Node = Parameters<
  NonNullable<Parameters<ReturnType<typeof syntaxTree>["iterate"]>[0]["enter"]>
>[0];

function quoteLines(state: EditorState, from: number, to: number, into: number[]): void {
  for (let line = state.doc.lineAt(from); ; line = state.doc.line(line.number + 1)) {
    into.push(line.from);
    if (line.to >= to || line.number === state.doc.lines) {
      return;
    }
  }
}

function hideNode(state: EditorState, node: Node, result: Rendering): void {
  if (LINE_MARKS.has(node.name)) {
    result.hidden.push(withSpace(state, node.from, node.to));
  } else if (INLINE_MARKS.has(node.name)) {
    result.hidden.push([node.from, node.to]);
  } else if (node.name === "Link") {
    const marks = node.node
      .getChildren("LinkMark")
      .map((mark): [number, number] => [mark.from, mark.to]);
    const parts = linkParts(marks, node.to);
    if (parts) {
      result.hidden.push(...parts.hide);
      result.linkTexts.push(parts.text);
    }
  }
}

/**
 * Markup rendered Markdown hides between `from` and `to`, except inside `[[wiki links]]`
 * (shown as pills) and, while the editor has focus, on lines a selection touches. The text
 * itself never changes.
 */
export function findRendering(
  state: EditorState,
  from = 0,
  to = state.doc.length,
  focused = true,
): Rendering {
  const active = focused ? activeSpans(state) : [];
  const wiki = wikiSpans(state, from, to);
  const shown = (a: number, b: number): boolean => touches(active, a, b) || touches(wiki, a, b);
  const result: Rendering = { hidden: [], quoteLines: [], linkTexts: [] };
  syntaxTree(state).iterate({
    from,
    to,
    enter: (node) => {
      if (node.name === "Blockquote") {
        quoteLines(state, node.from, node.to, result.quoteLines);
      } else if (!shown(node.from, node.to)) {
        hideNode(state, node, result);
      }
    },
  });
  result.hidden.sort((a, b) => a[0] - b[0]);
  result.quoteLines = [...new Set(result.quoteLines)].sort((a, b) => a - b);
  return result;
}
