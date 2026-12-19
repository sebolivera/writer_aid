import assert from "node:assert/strict";
import { test } from "node:test";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { DEFAULT_CONFIG } from "../src/config";
import { baseExtensions, configExtensions } from "../src/extensions";
import { setMarksEffect } from "../src/readmarks";

function shownMarks(state: EditorState): number {
  let count = 0;
  for (const source of state.facet(EditorView.decorations)) {
    if (typeof source !== "function") {
      source.between(0, state.doc.length, (_from, _to, value) => {
        if (String(value.spec.class).includes("cm-wa-mark")) {
          count += 1;
        }
      });
    }
  }
  return count;
}

test("turning marks off hides them, on shows them again", () => {
  const configured = new Compartment();
  const ignore = (): void => undefined;
  let state = EditorState.create({
    doc: "Fog on the glass.",
    extensions: [baseExtensions(ignore, ignore), configured.of(configExtensions(DEFAULT_CONFIG))],
  });
  const fix = { from: 0, to: 3, kind: "fix", note: "" } as const;
  state = state.update({ effects: setMarksEffect.of([fix]) }).state;
  assert.equal(shownMarks(state), 1, "shown");
  const off = { ...DEFAULT_CONFIG, marks: false };
  state = state.update({ effects: configured.reconfigure(configExtensions(off)) }).state;
  assert.equal(shownMarks(state), 0, "hidden");
  state = state.update({ effects: configured.reconfigure(configExtensions(DEFAULT_CONFIG)) }).state;
  assert.equal(shownMarks(state), 1, "shown again");
});

test("every mark is decorated, wherever the cursor is", () => {
  const ignore = (): void => undefined;
  const doc = "Fog on the glass.\n\nSalt in the air.\n\nThe tide came in.";
  let state = EditorState.create({
    doc,
    selection: { anchor: doc.length },
    extensions: [baseExtensions(ignore, ignore), configExtensions(DEFAULT_CONFIG)],
  });
  const spans = [
    { from: 0, to: 3, kind: "fix", note: "" },
    { from: 19, to: 23, kind: "cut", note: "" },
    { from: 40, to: 44, kind: "good", note: "" },
  ] as const;
  state = state.update({ effects: setMarksEffect.of(spans) }).state;
  for (const anchor of [0, 21, doc.length]) {
    state = state.update({ selection: { anchor } }).state;
    assert.equal(shownMarks(state), spans.length, `cursor at ${anchor}`);
  }
});
