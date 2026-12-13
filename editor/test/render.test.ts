import assert from "node:assert/strict";
import { test } from "node:test";
import { ensureSyntaxTree } from "@codemirror/language";
import { EditorSelection, EditorState } from "@codemirror/state";
import { proseMarkdown } from "../src/language";
import { findRendering, type Rendering } from "../src/render/find";

type Found = Rendering & { text: string[] };

function render(doc: string, cursor = doc.length, anchor = cursor): Found {
  const state = EditorState.create({
    doc,
    selection: EditorSelection.single(anchor, cursor),
    extensions: proseMarkdown,
  });
  ensureSyntaxTree(state, doc.length, 5000);
  const found = findRendering(state);
  return { ...found, text: found.hidden.map(([from, to]) => doc.slice(from, to)) };
}

const tail = "\n\nEnd.";

test("emphasis, strong and strike marks hide away from the cursor", () => {
  const doc = `She *ran*, **fast**, _very_ ~~slow~~ fast.${tail}`;
  assert.deepEqual(render(doc).text, ["*", "*", "**", "**", "_", "_", "~~", "~~"]);
});

test("the line with the cursor shows its markup", () => {
  assert.deepEqual(render(`She *ran*.${tail}`, 3).text, []);
  assert.deepEqual(render("# Title\n\nShe *ran*.", 0).text, ["*", "*"]);
});

test("without focus every line is rendered", () => {
  const doc = "She *ran*.";
  const state = EditorState.create({ doc, selection: { anchor: 3 }, extensions: proseMarkdown });
  ensureSyntaxTree(state, doc.length, 5000);
  assert.equal(findRendering(state, 0, doc.length, false).hidden.length, 2);
});

test("a selection reveals every line it touches", () => {
  const doc = "*a* one\n*b* two\n*c* three";
  assert.deepEqual(render(doc, 10, 1).text, ["*", "*"], "only the third line stays rendered");
});

test("heading and quote marks hide with their space", () => {
  const doc = `## Chapter\n\n> She said.\n> Twice.${tail}`;
  const found = render(doc);
  assert.deepEqual(found.text, ["## ", "> ", "> "]);
  assert.deepEqual(
    found.quoteLines.map((at) => doc.slice(at, at + 2)),
    ["> ", "> "],
  );
});

test("Markdown links show only their text", () => {
  const doc = `See [the map](https://example.org "Map") now.${tail}`;
  const found = render(doc);
  assert.deepEqual(found.text, ["[", '](https://example.org "Map")']);
  assert.deepEqual(
    found.linkTexts.map(([from, to]) => doc.slice(from, to)),
    ["the map"],
  );
});

test("wiki links, rules and French spacing are left alone", () => {
  const doc = `[[Iris_Vane]] et [[@0123456789abcdefghjkmnpqrs|*x*]]\n\n---\n\n« *Vite* ! »${tail}`;
  assert.deepEqual(render(doc).text, ["*", "*"]);
});

test("the text itself is never changed", () => {
  const doc = `# A\n\n*b* **c** > d${tail}`;
  const state = EditorState.create({ doc, extensions: proseMarkdown });
  ensureSyntaxTree(state, doc.length, 5000);
  findRendering(state);
  assert.equal(state.doc.toString(), doc);
});
