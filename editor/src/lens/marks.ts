import type { Range } from "@codemirror/state";
import { Decoration, type DecorationSet } from "@codemirror/view";
import type { Analysis } from "./analyze";
import { longSentences } from "./explain";

const filterMark = Decoration.mark({ class: "cm-wa-filter" });
const longMark = Decoration.mark({ class: "cm-wa-long" });
const repeatOn = Decoration.mark({ class: "cm-wa-repeat cm-wa-repeat-on" });
const repeatOff = Decoration.mark({ class: "cm-wa-repeat" });

/**
 * Decorations for an analysis: repeated words (the chain `active` highlighted), filter
 * words and long sentences. What each means is said by the lens card, not by a tooltip.
 */
export function lensDecorations(analysis: Analysis, active: number | null): DecorationSet {
  const ranges: Range<Decoration>[] = longSentences(analysis).map((s) =>
    longMark.range(s.from, s.to),
  );
  for (const repeat of analysis.repeats) {
    const mark = repeat.group === active ? repeatOn : repeatOff;
    ranges.push(mark.range(repeat.from, repeat.to));
  }
  for (const filter of analysis.filters) {
    ranges.push(filterMark.range(filter.from, filter.to));
  }
  return Decoration.set(ranges, true);
}

/** The repeat chain at `pos`, if a repeated word is there. */
export function groupAt(analysis: Analysis, pos: number): number | null {
  const found = analysis.repeats.find((repeat) => repeat.from <= pos && pos <= repeat.to);
  return found ? found.group : null;
}
