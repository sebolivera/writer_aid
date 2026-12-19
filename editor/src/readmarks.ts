import { StateEffect, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView } from "@codemirror/view";
import { MARK_INKS } from "./colors";
import { MARK_KINDS, MARK_NAMES, type MarkKind, type MarkSpan } from "./markspans";
import { type TipSource, tipSources } from "./tip/state";

/** Replaces the reading marks shown on the text. */
export const setMarksEffect = StateEffect.define<readonly MarkSpan[]>();

function decorate(spans: readonly MarkSpan[]): DecorationSet {
  return Decoration.set(
    spans.map((span) =>
      Decoration.mark({ class: `cm-wa-mark cm-wa-mark-${span.kind}`, span }).range(
        span.from,
        span.to,
      ),
    ),
    true,
  );
}

/**
 * Reading marks (ADR 0019) as read-only highlights: they follow the text as it is edited and
 * never change it. Kept while hidden, so showing them again needs no reload.
 */
export const readMarksField = StateField.define<DecorationSet>({
  create: () => Decoration.none,
  update(marks, tr) {
    let next = marks.map(tr.changes);
    for (const effect of tr.effects) {
      if (effect.is(setMarksEffect)) {
        next = decorate(effect.value);
      }
    }
    return next;
  },
});

/*
 * Never color alone, never the edit lens's dotted or dashed lines, never spelling's wavy one:
 * Fix has a line above and below, Cut is struck through, Check fact a double underline, Idea
 * an overline, Good a solid underline. Every mark has a light tint of its ink.
 */
const LINES: Readonly<Record<MarkKind, [string, string]>> = {
  fix: ["underline overline", "solid"],
  cut: ["line-through", "solid"],
  check: ["underline", "double"],
  idea: ["overline", "solid"],
  good: ["underline", "solid"],
};

const kinds = Object.fromEntries(
  MARK_KINDS.map((kind) => [
    `.cm-wa-mark-${kind}`,
    {
      backgroundColor: `color-mix(in srgb, ${MARK_INKS[kind]} 16%, transparent)`,
      textDecorationLine: LINES[kind][0],
      textDecorationStyle: LINES[kind][1],
      textDecorationColor: MARK_INKS[kind],
      textDecorationThickness: kind === "fix" ? "1.5px" : "2px",
    },
  ]),
);

const markTheme = EditorView.baseTheme({
  ".cm-wa-mark": {
    textUnderlineOffset: "0.22em",
    textDecorationSkipInk: "none",
    borderRadius: "2px",
  },
  ...kinds,
});

/** The card of a reading mark: its kind in its ink, and the reader's note. */
const markTips: TipSource = {
  name: "mark",
  priority: 30,
  selector: ".cm-wa-mark",
  at(view, pos) {
    const found: MarkSpan[] = [];
    view.state.field(readMarksField).between(pos, pos, (from, to, value) => {
      const span: unknown = value.spec.span;
      if (found.length === 0 && from <= pos && pos <= to && span && typeof span === "object") {
        found.push({ ...(span as MarkSpan), from, to });
      }
    });
    const span = found[0];
    if (!span) {
      return null;
    }
    return {
      from: span.from,
      to: span.to,
      key: `mark:${span.from}:${span.kind}:${span.note}`,
      render: () => ({
        sections: [
          {
            ink: MARK_INKS[span.kind],
            heading: MARK_NAMES[span.kind],
            body: [span.note.trim() || "No note."],
          },
        ],
        actions: [],
      }),
    };
  },
};

/** Shows the reading marks; part of the config while `marks` is on. */
export const showReadMarks = [
  readMarksField,
  EditorView.decorations.from(readMarksField),
  markTheme,
  tipSources.of(markTips),
];
