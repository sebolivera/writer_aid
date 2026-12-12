import assert from "node:assert/strict";
import { test } from "node:test";
import { ensureSyntaxTree } from "@codemirror/language";
import { EditorState } from "@codemirror/state";
import { proseMarkdown } from "../src/language";
import { linkAt, openable } from "../src/linkat";
import { indexTitles } from "../src/titles";

const ID = "01hz8e5c0q4w3v9m7k2j6t1abc";
const TITLES = indexTitles([
  { id: ID, title: "Maren", kind: "character", aliases: ["the keeper"] },
]);

function at(doc: string, marker: string): ReturnType<typeof linkAt> {
  const state = EditorState.create({ doc, extensions: proseMarkdown });
  ensureSyntaxTree(state, doc.length, 5000);
  return linkAt(state, doc.indexOf(marker), TITLES);
}

test("wiki links name their page, by id or by title", () => {
  const byId = `See [[@${ID}|her]] now.`;
  assert.deepEqual(at(byId, "her"), { kind: "page", page: ID, text: `[[@${ID}|her]]` });
  assert.deepEqual(at("Ask [[the keeper]].", "keeper"), {
    kind: "page",
    page: ID,
    text: "[[the keeper]]",
  });
  assert.deepEqual(at("A [[Nobody]] here.", "Nobody"), {
    kind: "page",
    page: null,
    text: "[[Nobody]]",
  });
});

test("Markdown links and bare addresses give their web address", () => {
  const md = "Read [the map](https://example.org/map) first.";
  assert.deepEqual(at(md, "the map"), { kind: "web", url: "https://example.org/map" });
  assert.deepEqual(at(md, "example"), { kind: "web", url: "https://example.org/map" });
  const bare = "Go to https://example.org/x today.";
  assert.deepEqual(at(bare, "example"), { kind: "web", url: "https://example.org/x" });
  assert.equal(at("Plain words only.", "words"), null);
});

test("only web and mail addresses may be opened", () => {
  for (const url of ["https://example.org", "http://a.b/c", "mailto:me@example.org"]) {
    assert.ok(openable(url), url);
  }
  for (const url of ["file:///etc/passwd", "javascript:alert(1)", "www.example.org", "https://"]) {
    assert.ok(!openable(url), url);
  }
});
