import assert from "node:assert/strict";
import { test } from "node:test";
import { DEFAULT_CONFIG, parseConfig } from "../src/config";
import { markTitle, parseMarks } from "../src/markspans";

test("byte offsets become UTF-16 spans in text order", () => {
  const doc = "Café 🙂 noir. Plain end.";
  const json = JSON.stringify([
    { id: "b", kind: "cut", note: "", from: 17, to: 27 },
    { id: "a", kind: "fix", note: "tighter", from: 0, to: 5 },
  ]);
  const spans = parseMarks(json, doc);
  assert.deepEqual(
    spans.map((span) => [doc.slice(span.from, span.to), span.kind, span.note]),
    [
      ["Café", "fix", "tighter"],
      ["Plain end.", "cut", ""],
    ],
  );
});

test("bad entries are left out", () => {
  const doc = "short";
  const json = JSON.stringify([
    { kind: "fix", from: 3, to: 3 },
    { kind: "fix", from: 4, to: 2 },
    { kind: "fix", from: 0, to: 99 },
    { kind: "later", from: 0, to: 2 },
    { kind: "good", from: -1, to: 2 },
    "nonsense",
    { kind: "good", from: 0, to: 5 },
  ]);
  assert.deepEqual(parseMarks(json, doc), [{ from: 0, to: 5, kind: "good", note: "" }]);
  assert.deepEqual(parseMarks("not json", doc), []);
  assert.deepEqual(parseMarks("{}", doc), []);
});

test("titles name the kind, then the note", () => {
  assert.equal(markTitle({ from: 0, to: 1, kind: "check", note: "" }), "Check fact");
  assert.equal(markTitle({ from: 0, to: 1, kind: "cut", note: "slow" }), "Cut: slow");
});

test("marks show by default and can be hidden", () => {
  assert.equal(DEFAULT_CONFIG.marks, true);
  assert.equal(parseConfig('{"marks":false}', DEFAULT_CONFIG).marks, false);
  assert.equal(parseConfig('{"marks":"no"}', DEFAULT_CONFIG).marks, true);
});
