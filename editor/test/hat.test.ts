import assert from "node:assert/strict";
import { test } from "node:test";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { type Config, DEFAULT_CONFIG, parseConfig } from "../src/config";
import { baseExtensions, configExtensions } from "../src/extensions";
import { setMarksEffect } from "../src/readmarks";
import { tipSources } from "../src/tip/state";

function marked(state: EditorState): number {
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

function spellcheck(state: EditorState): string | undefined {
  const attributes = state.facet(EditorView.contentAttributes);
  const found = attributes.filter((set) => typeof set !== "function" && "spellcheck" in set);
  const last = found.at(-1);
  return typeof last === "object" ? String(Reflect.get(last, "spellcheck")) : undefined;
}

test("draft is read from the config and off by default", () => {
  assert.equal(DEFAULT_CONFIG.draft, false);
  assert.equal(parseConfig('{"draft":true}', DEFAULT_CONFIG).draft, true);
  assert.equal(parseConfig('{"draft":"yes"}', DEFAULT_CONFIG).draft, false);
});

test("the draft hat hides marks and cards; edit brings back the same settings", () => {
  const configured = new Compartment();
  const ignore = (): void => undefined;
  const edit: Config = { ...DEFAULT_CONFIG, spelling: "en", lens: true };
  let state = EditorState.create({
    doc: "Fog on the glass.",
    extensions: [baseExtensions(ignore, ignore), configured.of(configExtensions(edit))],
  });
  const fix = { from: 0, to: 3, kind: "fix", note: "" } as const;
  state = state.update({ effects: setMarksEffect.of([fix]) }).state;
  const cards = state.facet(tipSources).map((source) => source.name);
  assert.equal(marked(state), 1, "marks in edit");
  assert.equal(spellcheck(state), "false", "our checker, not the WebView's");
  const draft = parseConfig('{"draft":true}', edit);
  state = state.update({ effects: configured.reconfigure(configExtensions(draft)) }).state;
  assert.equal(marked(state), 0, "no marks in draft");
  assert.deepEqual(state.facet(tipSources), [], "no cards in draft");
  assert.equal(spellcheck(state), "false", "no WebView underlines either");
  const back = parseConfig('{"draft":false}', draft);
  assert.deepEqual(back, edit, "the individual settings are untouched");
  state = state.update({ effects: configured.reconfigure(configExtensions(back)) }).state;
  assert.equal(marked(state), 1, "marks again");
  assert.deepEqual(
    state.facet(tipSources).map((source) => source.name),
    cards,
    "the same cards again",
  );
});
