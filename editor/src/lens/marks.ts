import type { Range, Text } from "@codemirror/state";
import { Decoration, type DecorationSet, WidgetType } from "@codemirror/view";
import type { Analysis } from "./analyze";
import { lengthOf, type Sentence } from "./sentences";

/** A slim bar in the margin of a paragraph: one segment per sentence, sized by its share. */
class BarsWidget extends WidgetType {
  readonly key: string;
  readonly parts: ReadonlyArray<{ chars: number; words: number }>;

  constructor(sentences: readonly Sentence[]) {
    super();
    this.parts = sentences.map((s) => ({ chars: Math.max(1, s.to - s.from), words: s.words }));
    this.key = this.parts.map((part) => `${part.chars}:${part.words}`).join(",");
  }

  override eq(other: BarsWidget): boolean {
    return other.key === this.key;
  }

  override toDOM(): HTMLElement {
    const bars = document.createElement("span");
    bars.className = "cm-wa-bars";
    bars.setAttribute("aria-hidden", "true");
    for (const part of this.parts) {
      const bar = document.createElement("span");
      bar.className = `cm-wa-bar cm-wa-bar-${lengthOf(part.words)}`;
      bar.style.flexGrow = String(part.chars);
      bar.title = `${part.words} words`;
      bars.append(bar);
    }
    return bars;
  }

  override ignoreEvent(): boolean {
    return true;
  }
}

const filterMark = Decoration.mark({ class: "cm-wa-filter", attributes: { title: "Filter word" } });
const lensLine = Decoration.line({ class: "cm-wa-lensed" });

function repeatMark(group: number, active: boolean): Decoration {
  return Decoration.mark({
    class: active ? "cm-wa-repeat cm-wa-repeat-on" : "cm-wa-repeat",
    attributes: { "data-wa-group": String(group), title: "Used again nearby" },
  });
}

function barRanges(doc: Text, sentences: readonly Sentence[]): Range<Decoration>[] {
  const ranges: Range<Decoration>[] = [];
  let index = 0;
  while (index < sentences.length) {
    const first = sentences[index];
    if (!first) {
      break;
    }
    const line = doc.lineAt(first.from);
    const group: Sentence[] = [];
    for (let s = sentences[index]; s && s.from <= line.to; s = sentences[++index]) {
      group.push(s);
    }
    ranges.push(lensLine.range(line.from));
    ranges.push(Decoration.widget({ widget: new BarsWidget(group), side: -1 }).range(line.from));
  }
  return ranges;
}

/** Decorations for an analysis of `doc`; the repeat chain `active` is highlighted. */
export function lensDecorations(
  doc: Text,
  analysis: Analysis,
  active: number | null,
): DecorationSet {
  const ranges: Range<Decoration>[] = barRanges(doc, analysis.sentences);
  for (const repeat of analysis.repeats) {
    ranges.push(repeatMark(repeat.group, repeat.group === active).range(repeat.from, repeat.to));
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
