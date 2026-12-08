import assert from "node:assert/strict";
import { test } from "node:test";
import { Compartment, EditorState } from "@codemirror/state";
import { DEFAULT_CONFIG, parseConfig } from "../src/config";
import { configExtensions } from "../src/extensions";
import { analyze, pageSummary } from "../src/lens/analyze";
import { guessLanguage } from "../src/lens/language";
import { findSentences, lengthOf } from "../src/lens/sentences";

test("sentences split on end marks and paragraphs, with their word counts", () => {
  const text = "She did not run. Why? “Faster,” said the carter.\nNew paragraph here";
  const found = findSentences(text).map((s) => [text.slice(s.from, s.to), s.words]);
  assert.deepEqual(found, [
    ["She did not run.", 4],
    ["Why?", 1],
    ["“Faster,” said the carter.", 4],
    ["New paragraph here", 3],
  ]);
});

test("abbreviations, headings and scene breaks do not make sentences", () => {
  assert.equal(findSentences("Mr. Brandt came. M. Dupont aussi.").length, 2);
  assert.equal(findSentences("# Chapter One\n\n* * *\n").length, 0);
});

test("French sentences end inside guillemets", () => {
  const text = "Il dit\u202f: «\u202fNon\u202f!\u202f» Puis il partit. « Va ! » cria-t-il.";
  const found = findSentences(text).map((s) => text.slice(s.from, s.to));
  assert.deepEqual(found, [
    "Il dit\u202f: «\u202fNon\u202f!\u202f»",
    "Puis il partit.",
    "« Va ! »",
    "cria-t-il.",
  ]);
});

test("lengths are short, medium, long and very long", () => {
  assert.deepEqual([3, 12, 25, 40].map(lengthOf), ["short", "medium", "long", "very-long"]);
});

test("the summary gives the average and the longest sentence", () => {
  const summary = pageSummary("One two three. One two three four five six seven.");
  assert.equal(summary.sentences, 2);
  assert.equal(summary.average, 5);
  assert.equal(summary.longest?.words, 7);
  assert.equal(pageSummary("").longest, null);
});

test("toggling the lens never changes the text", () => {
  const doc = "She felt that the lamp was very cold. The lamp hummed.";
  const lens = new Compartment();
  const off = DEFAULT_CONFIG;
  const on = parseConfig('{"lens":true,"lensLanguage":"fr"}', off);
  assert.equal(on.lens, true);
  let state = EditorState.create({ doc, extensions: lens.of(configExtensions(off)) });
  for (const config of [on, off, on]) {
    const tr = state.update({ effects: lens.reconfigure(configExtensions(config)) });
    assert.equal(tr.docChanged, false);
    state = tr.state;
    assert.equal(state.doc.toString(), doc);
  }
  assert.equal(parseConfig('{"lensLanguage":"de"}', on).lensLanguage, "fr", "invalid ignored");
});

/** A synthetic scene of `count` words, English with some repeats and filter words. */
function longScene(count: number): string {
  const words = "the archive stood on its black rock and she felt the lamp was very cold".split(
    " ",
  );
  const out: string[] = [];
  for (let n = 0; n < count; n++) {
    out.push(words[n % words.length] ?? "word");
    if (n % 17 === 16) out.push(n % 85 === 84 ? "word.\n\n" : "word.");
  }
  return out.join(" ");
}

test("a 10,000-word scene is read quickly", () => {
  const text = longScene(10_000);
  const started = performance.now();
  for (let run = 0; run < 5; run++) {
    const language = guessLanguage(text);
    analyze(text, language);
    pageSummary(text);
  }
  const each = (performance.now() - started) / 5;
  assert.ok(each < 400, `whole page in ${each.toFixed(0)} ms`);
  const visible = performance.now();
  analyze(text.slice(0, 8000), "en");
  assert.ok(performance.now() - visible < 50, "a screenful is instant");
});
