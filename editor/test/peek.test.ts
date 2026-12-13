import assert from "node:assert/strict";
import { test } from "node:test";
import { kindName } from "../src/linktip";
import { parsePeek } from "../src/peek";

test("a peek reads the app's answer, and needs an id", () => {
  const json = JSON.stringify({ id: "p1", title: "Maren", kind: "character", summary: "Keeper." });
  assert.deepEqual(parsePeek(json), {
    id: "p1",
    title: "Maren",
    kind: "character",
    trashed: false,
    summary: "Keeper.",
    excerpt: "",
    gone: false,
  });
  assert.equal(parsePeek(JSON.stringify({ id: "p2", gone: true }))?.gone, true);
  assert.equal(parsePeek('{"title":"x"}'), null);
  assert.equal(parsePeek("not json"), null);
});

test("kinds read as words", () => {
  assert.equal(kindName("character"), "Character");
  assert.equal(kindName("story_note"), "Story note");
  assert.equal(kindName(""), "");
});
