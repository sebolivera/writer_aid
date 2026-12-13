import { StateEffect, StateField } from "@codemirror/state";
import { field, parseJson } from "./json";

/** What the app says about a linked page, for its peek card. Kept in memory only. */
export interface Peek {
  id: string;
  title: string;
  kind: string;
  trashed: boolean;
  /** Synopsis or summary field; empty when the page has none. */
  summary: string;
  /** The first lines of its text, when it has no summary. */
  excerpt: string;
  /** No such page in this vault (deleted for good, or never synced here). */
  gone: boolean;
}

/** Pages peeked at most recently, kept for redrawing their cards. */
const KEPT = 20;

function text(value: unknown, key: string): string {
  const found = field(value, key);
  return typeof found === "string" ? found : "";
}

/** Reads `{id, title, kind, trashed, summary, excerpt, gone}`; null without an id. */
export function parsePeek(json: string): Peek | null {
  const raw = parseJson(json);
  const id = text(raw, "id");
  if (id === "") {
    return null;
  }
  return {
    id,
    title: text(raw, "title"),
    kind: text(raw, "kind"),
    trashed: field(raw, "trashed") === true,
    summary: text(raw, "summary"),
    excerpt: text(raw, "excerpt"),
    gone: field(raw, "gone") === true,
  };
}

/** The app answered a peek. */
export const setPeekEffect = StateEffect.define<Peek>();

/** Recent peeks by page id; the newest last. */
export const peekField = StateField.define<ReadonlyMap<string, Peek>>({
  create: () => new Map(),
  update(peeks, tr) {
    let next = peeks;
    for (const effect of tr.effects) {
      if (effect.is(setPeekEffect)) {
        const fresh = new Map(next);
        fresh.delete(effect.value.id);
        fresh.set(effect.value.id, effect.value);
        for (const old of fresh.keys()) {
          if (fresh.size <= KEPT) {
            break;
          }
          fresh.delete(old);
        }
        next = fresh;
      }
    }
    return next;
  },
});
