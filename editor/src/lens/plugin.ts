import { StateEffect } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  type EditorView,
  type PluginValue,
  ViewPlugin,
  type ViewUpdate,
} from "@codemirror/view";
import { type Analysis, analyze, type LensLanguage, pageSummary, resolveLanguage } from "./analyze";
import { type Found, issuesAt } from "./explain";
import { groupAt, lensDecorations } from "./marks";
import type { Summary } from "./sentences";
import type { Language } from "./words";

/** Fresh lens results are ready to show. */
export const lensTick = StateEffect.define<null>();

/** Quiet time after typing or scrolling before the lens looks again, in ms. */
const DELAY = 250;
/** Text read on each side of the visible part, in characters. */
const MARGIN = 3000;
/** Text read to guess the language, in characters. */
const SAMPLE = 20_000;

/** The edit lens of one editor: reads the visible text (and some around it) after a pause. */
export class LensView implements PluginValue {
  decorations: DecorationSet = Decoration.none;
  /** The page's language, as set or guessed. */
  language: Language = "en";
  /** Sentence lengths of the whole page. */
  summary: Summary = { sentences: 0, average: 0, longest: null };
  private readonly setting: LensLanguage;
  private readonly view: EditorView;
  private analysis: Analysis | null = null;
  private covered = { from: 0, to: 0 };
  private stale = false;
  private hovered: number | null = null;
  private cursorGroup: number | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;

  /** Reads the visible text at once. */
  constructor(view: EditorView, setting: LensLanguage) {
    this.view = view;
    this.setting = setting;
    this.read(true);
    this.decorations = this.build();
  }

  update(update: ViewUpdate): void {
    if (update.docChanged) {
      this.decorations = this.decorations.map(update.changes);
      this.stale = true;
      this.schedule();
    } else if (update.viewportChanged && !this.covers(update.view)) {
      this.schedule();
    }
    const ticked = update.transactions.some((tr) => tr.effects.some((e) => e.is(lensTick)));
    const group = this.stale || !this.analysis ? null : groupAt(this.analysis, this.head());
    if (ticked || group !== this.cursorGroup) {
      this.cursorGroup = group;
      this.decorations = this.build();
    }
  }

  destroy(): void {
    clearTimeout(this.timer);
  }

  /** What the marks at `pos` are, or null (also while the lens is reading again). */
  found(pos: number): Found | null {
    const analysis = this.stale ? null : this.analysis;
    const { state } = this.view;
    return analysis ? issuesAt(analysis, pos, (a, b) => state.sliceDoc(a, b)) : null;
  }

  /** Highlights the repeat chain at `pos`; `null` (or a spot with no repeat) clears it. */
  point(pos: number | null): void {
    const analysis = this.stale ? null : this.analysis;
    const group = analysis && pos !== null ? groupAt(analysis, pos) : null;
    if (group !== this.hovered) {
      this.hovered = group;
      this.view.dispatch({ effects: lensTick.of(null) });
    }
  }

  private head(): number {
    return this.view.state.selection.main.head;
  }

  private covers(view: EditorView): boolean {
    const { from, to } = view.viewport;
    return !this.stale && from >= this.covered.from && to <= this.covered.to;
  }

  private schedule(): void {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.timer = undefined;
      this.read(this.stale);
      this.view.dispatch({ effects: lensTick.of(null) });
    }, DELAY);
  }

  private read(whole: boolean): void {
    const { state, viewport } = this.view;
    const { doc } = state;
    const from = doc.lineAt(Math.max(0, viewport.from - MARGIN)).from;
    const to = doc.lineAt(Math.min(doc.length, viewport.to + MARGIN)).to;
    if (whole) {
      this.language = resolveLanguage(this.setting, state.sliceDoc(0, SAMPLE));
      this.summary = pageSummary(doc.toString());
    }
    this.analysis = analyze(state.sliceDoc(from, to), this.language, from);
    this.covered = { from, to };
    this.stale = false;
  }

  private build(): DecorationSet {
    if (!this.analysis || this.stale) {
      return this.decorations;
    }
    return lensDecorations(this.analysis, this.hovered ?? this.cursorGroup);
  }
}

function textAt(view: EditorView, event: MouseEvent): number | null {
  return view.posAtCoords({ x: event.clientX, y: event.clientY });
}

/**
 * The lens plugin for a language setting. Pointing at a repeated word, or tapping it,
 * highlights its chain; the card comes from the editor's tips (`tip.ts`).
 */
export function lensPlugin(setting: LensLanguage): ViewPlugin<LensView> {
  return ViewPlugin.define((view) => new LensView(view, setting), {
    decorations: (lens) => lens.decorations,
    eventHandlers: {
      mousemove(event, view) {
        this.point(textAt(view, event));
      },
      mouseout(event, view) {
        const to = event.relatedTarget;
        if (!(to instanceof Node && view.contentDOM.contains(to))) {
          this.point(null);
        }
      },
      click(event, view) {
        this.point(textAt(view, event));
      },
    },
  });
}
