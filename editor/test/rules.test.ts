import assert from "node:assert/strict";
import { test } from "node:test";
import { ensureSyntaxTree } from "@codemirror/language";
import { EditorState } from "@codemirror/state";
import { proseMarkdown } from "../src/language";
import { findRules } from "../src/rules";

function rules(doc: string): string[] {
  const state = EditorState.create({ doc, extensions: proseMarkdown });
  ensureSyntaxTree(state, doc.length, 5000);
  return findRules(state).map(([from, to]) => doc.slice(from, to));
}

test("---, *** and ___ alone on a line are rules", () => {
  assert.deepEqual(rules("One.\n\n---\n\nTwo.\n\n***\n\n___\n\n* * *"), [
    "---",
    "***",
    "___",
    "* * *",
  ]);
});

test("a rule right under a line of text is a rule, not a heading underline", () => {
  assert.deepEqual(rules("She left.\n---\nHe stayed."), ["---"]);
  assert.deepEqual(rules("She left.\n***\nHe stayed.\n___"), ["***", "___"]);
});

test("dashes inside a line are not rules", () => {
  assert.deepEqual(rules("Wait --- no.\n-- two\n--- and more"), []);
});
