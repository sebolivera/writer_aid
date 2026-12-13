import { Compartment, EditorState, Transaction } from "@codemirror/state";
import { EditorView, type ViewUpdate } from "@codemirror/view";
import { runCommand } from "./commands";
import { type Config, parseConfig } from "./config";
import { Debouncer } from "./debounce";
import { changeBetween } from "./diff";
import { baseExtensions, configExtensions } from "./extensions";
import { parseMarks } from "./markspans";
import { indexAtByte, utf8Length } from "./offsets";
import { parsePeek, setPeekEffect } from "./peek";
import { setMarksEffect } from "./readmarks";
import { type Emit, setTitlesEffect, titlesField } from "./state";
import { showFirstTip } from "./tip/hover";
import { EMPTY_TITLES, parseTitles, type Titles } from "./titles";

const CHANGE_DELAY = 400;
const CHANGE_MAX_WAIT = 2000;
const CURSOR_DELAY = 250;
/** How often, and how many times, `showTip` looks for its card while the text settles. */
const TIP_RETRY = 200;
const TIP_TRIES = 25;

function useEditContext(enabled: boolean): void {
  Reflect.set(EditorView, "EDIT_CONTEXT", enabled);
}

/** One mounted editor and its link to the app. */
export class Instance {
  private readonly parent: HTMLElement;
  private readonly emit: Emit;
  private readonly configured = new Compartment();
  private readonly changes: Debouncer;
  private readonly cursor: Debouncer;
  private view: EditorView;
  private config: Config;
  private titles: Titles = EMPTY_TITLES;
  private sentCursor = -1;

  /** Mounts an empty editor in `parent`. */
  constructor(parent: HTMLElement, config: Config, emit: Emit) {
    this.parent = parent;
    this.config = config;
    this.emit = emit;
    this.changes = new Debouncer(
      () => emit("change", this.getDoc()),
      CHANGE_DELAY,
      CHANGE_MAX_WAIT,
    );
    this.cursor = new Debouncer(() => this.sendCursor(), CURSOR_DELAY);
    useEditContext(config.editContext);
    this.view = new EditorView({ parent, state: this.createState("") });
    document.addEventListener("visibilitychange", this.onVisibility);
    window.addEventListener("pagehide", this.onPageHide);
  }

  /** The full text. */
  getDoc(): string {
    return this.view.state.doc.toString();
  }

  /** Shows `doc` with a fresh undo history, dropping pending events; no-op if unchanged. */
  setDoc(doc: string): void {
    if (doc === this.getDoc()) {
      return;
    }
    this.changes.cancel();
    this.cursor.cancel();
    this.sentCursor = -1;
    this.view.setState(this.createState(doc));
    this.view.scrollDOM.scrollTop = 0;
  }

  /** Changes the text to `doc`, only where it differs: cursor and scrolling stay. */
  updateDoc(doc: string): void {
    const now = this.getDoc();
    const next = doc.replace(/\r\n?/g, "\n");
    if (now !== next) {
      this.view.dispatch({
        changes: changeBetween(now, next),
        annotations: Transaction.addToHistory.of(false),
      });
      this.changes.cancel();
    }
  }

  /** Applies a partial JSON config on top of the current one. */
  setConfig(json: string): void {
    const next = parseConfig(json, this.config);
    const rebuild = next.editContext !== this.config.editContext;
    this.config = next;
    if (rebuild) {
      this.rebuild();
    } else {
      this.view.dispatch({ effects: this.configured.reconfigure(configExtensions(next)) });
    }
  }

  /** Replaces the known pages from a JSON array. */
  setTitles(json: string): void {
    this.titles = parseTitles(json);
    this.view.dispatch({ effects: setTitlesEffect.of(this.titles) });
  }

  /** Shows reading marks: a JSON array of `{from, to, kind, note}` in UTF-8 bytes of the text. */
  setMarks(json: string): void {
    this.view.dispatch({ effects: setMarksEffect.of(parseMarks(json, this.getDoc())) });
  }

  /** Redraws a link's peek card with what the app found: `{id, title, kind, …}` or `{id, gone}`. */
  setPeek(json: string): void {
    const peek = parsePeek(json);
    if (peek) {
      this.view.dispatch({ effects: setPeekEffect.of(peek) });
    }
  }

  /** Opens the first card of `source` (spell, mark, lens, link) once one shows: for screenshots. */
  showTip(source: string, tries = TIP_TRIES): void {
    const attempt = (): void => {
      if (!showFirstTip(this.view, source) && tries > 1) {
        setTimeout(() => this.showTip(source, tries - 1), TIP_RETRY);
      }
    };
    // Placed after the fonts load, so the card is measured at its final width.
    document.fonts.ready.then(attempt, attempt);
  }

  /** Runs a named command; see {@link runCommand}. */
  exec(command: string): boolean {
    return runCommand(this.view, command);
  }

  /** Focuses the text (on phones this opens the keyboard). */
  focus(): void {
    this.view.focus();
  }

  /** Moves the cursor to a UTF-8 byte offset and centers it. */
  setCursor(offset: number): void {
    const pos = indexAtByte(this.getDoc(), Number.isFinite(offset) ? offset : 0);
    this.view.dispatch({
      selection: { anchor: pos },
      effects: EditorView.scrollIntoView(pos, { y: "center" }),
    });
  }

  /** Removes the editor; pending events are dropped. */
  destroy(): void {
    this.changes.cancel();
    this.cursor.cancel();
    document.removeEventListener("visibilitychange", this.onVisibility);
    window.removeEventListener("pagehide", this.onPageHide);
    this.view.destroy();
  }

  private readonly onVisibility = (): void => {
    if (document.visibilityState === "hidden") {
      this.flush();
    }
  };

  private readonly onPageHide = (): void => this.flush();

  private flush(): void {
    this.changes.flush();
    this.cursor.flush();
  }

  private createState(doc: string): EditorState {
    return EditorState.create({
      doc,
      extensions: [
        baseExtensions(this.emit, (update) => this.onUpdate(update)),
        this.configured.of(configExtensions(this.config)),
        titlesField.init(() => this.titles),
      ],
    });
  }

  private onUpdate(update: ViewUpdate): void {
    if (update.docChanged) {
      this.changes.schedule();
    }
    if (update.docChanged || update.selectionSet) {
      this.cursor.schedule();
    }
    if (update.focusChanged && !update.view.hasFocus) {
      queueMicrotask(() => this.flush());
    }
  }

  private sendCursor(): void {
    const { state } = this.view;
    const offset = utf8Length(state.sliceDoc(0, state.selection.main.head));
    if (offset !== this.sentCursor) {
      this.sentCursor = offset;
      this.emit("cursor", String(offset));
    }
  }

  private rebuild(): void {
    const { state, hasFocus } = this.view;
    const scrollTop = this.view.scrollDOM.scrollTop;
    this.view.destroy();
    useEditContext(this.config.editContext);
    const effects = this.configured.reconfigure(configExtensions(this.config));
    this.view = new EditorView({ parent: this.parent, state: state.update({ effects }).state });
    this.view.scrollDOM.scrollTop = scrollTop;
    if (hasFocus) {
      this.view.focus();
    }
  }
}
