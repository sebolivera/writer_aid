import assert from "node:assert/strict";
import { test } from "node:test";
import { fold, fuzzyMatch } from "../src/fuzzy";
import { parseTitles, resolveName } from "../src/titles";

function score(query: string, name: string): number {
  return fuzzyMatch(fold(query), fold(name))?.score ?? -1;
}

test("fold lowercases, strips accents and straightens quotes, keeping offsets", () => {
  assert.equal(fold("Zoë Ángel"), "zoe angel");
  assert.equal(fold("Mara’s"), "mara's");
  const name = "Ça va 🙂 Ünd";
  assert.equal(fold(name).length, name.length);
});

test("tiers: exact, prefix, word start, inside, scattered", () => {
  const exact = score("mara", "Mara");
  const prefix = score("mar", "Mara Quill");
  const word = score("qui", "Mara Quill");
  const inside = score("ill", "Mara Quill");
  const scattered = score("mql", "Mara Quill");
  assert.ok(exact > prefix && prefix > word && word > inside && inside > scattered);
  assert.ok(scattered > 0);
});

test("missing characters do not match", () => {
  assert.equal(fuzzyMatch("xyz", "mara quill"), null);
  assert.equal(fuzzyMatch("qm", "mara quill"), null);
});

test("scattered matches prefer word starts and report ranges", () => {
  assert.deepEqual(fuzzyMatch("sr", "the salt road")?.ranges, [4, 5, 9, 10]);
  assert.deepEqual(fuzzyMatch("sal", "the salt road")?.ranges, [4, 7]);
  assert.deepEqual(fuzzyMatch("xz", "axyz x")?.ranges, [1, 2, 3, 4]);
});

test("an empty query matches everything equally", () => {
  assert.deepEqual(fuzzyMatch("", "anything"), { score: 0, ranges: [] });
});

test("titles parse defensively and resolve by title or alias", () => {
  const titles = parseTitles(
    JSON.stringify([
      { id: "a", title: "Mara Quill", kind: "character", aliases: ["The Captain", 3] },
      { id: "b", title: "The Salt Road", kind: "place" },
      { id: "a", title: "Duplicate" },
      { title: "No id" },
      "junk",
    ]),
  );
  assert.equal(titles.pages.length, 2);
  assert.deepEqual(titles.byId.get("a")?.aliases, ["The Captain"]);
  assert.equal(resolveName(titles, " the captain ")?.id, "a");
  assert.equal(resolveName(titles, "THE SALT ROAD")?.id, "b");
  assert.equal(resolveName(titles, "Nowhere"), undefined);
  assert.equal(parseTitles("not json").pages.length, 0);
  assert.equal(parseTitles('{"id":"x"}').pages.length, 0);
});
