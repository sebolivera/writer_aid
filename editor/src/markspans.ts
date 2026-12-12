import { field, parseJson } from "./json";
import { indexAtByte, utf8Length } from "./offsets";

/** Kinds of reading marks, as `wa-domain` names them. */
export const MARK_KINDS = ["fix", "cut", "check", "idea", "good"] as const;

/** One kind of reading mark. */
export type MarkKind = (typeof MARK_KINDS)[number];

/** A reading mark on the text: UTF-16 positions in the document. */
export interface MarkSpan {
  from: number;
  to: number;
  kind: MarkKind;
  note: string;
}

/** What the writer reads for each kind, in tooltips. */
export const MARK_NAMES: Readonly<Record<MarkKind, string>> = {
  fix: "Fix",
  cut: "Cut",
  check: "Check fact",
  idea: "Idea",
  good: "Good",
};

function kindOf(value: unknown): MarkKind | undefined {
  return MARK_KINDS.find((kind) => kind === value);
}

function byteOf(value: unknown): number | undefined {
  return typeof value === "number" && Number.isInteger(value) && value >= 0 ? value : undefined;
}

/**
 * Reads `[{from, to, kind, note}]` with UTF-8 byte offsets into `doc` and gives UTF-16 spans.
 * Entries that are empty, reversed, past the end or of an unknown kind are left out.
 */
export function parseMarks(json: string, doc: string): MarkSpan[] {
  const raw = parseJson(json);
  if (!Array.isArray(raw)) {
    return [];
  }
  const bytes = utf8Length(doc);
  const spans: MarkSpan[] = [];
  for (const item of raw) {
    const kind = kindOf(field(item, "kind"));
    const fromByte = byteOf(field(item, "from"));
    const toByte = byteOf(field(item, "to"));
    if (kind === undefined || fromByte === undefined || toByte === undefined) {
      continue;
    }
    const from = indexAtByte(doc, fromByte);
    const to = indexAtByte(doc, toByte);
    if (from < to && toByte <= bytes) {
      const note = field(item, "note");
      spans.push({ from, to, kind, note: typeof note === "string" ? note : "" });
    }
  }
  return spans.sort((a, b) => a.from - b.from || a.to - b.to);
}

/** The tooltip of a mark: its kind, then its note if any. */
export function markTitle(span: MarkSpan): string {
  const name = MARK_NAMES[span.kind];
  return span.note === "" ? name : `${name}: ${span.note}`;
}
