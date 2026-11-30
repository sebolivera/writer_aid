import assert from "node:assert/strict";
import { test } from "node:test";
import { cleanTitle, findLinks, idLink, titleLink } from "../src/links";
import { findComments, findTk } from "../src/markers";

const ID = "01hz8e5c0q4w3v9m7k2j6t1abc";

test("id links are found with and without labels", () => {
  const text = `See [[@${ID}]] and [[@${ID}|the inn]].`;
  const [plain, labelled] = findLinks(text, 10);
  assert.deepEqual(plain, { from: 14, to: 14 + 31, byId: true, target: ID, label: "" });
  assert.deepEqual(labelled, {
    from: 50,
    to: 50 + 39,
    byId: true,
    target: ID,
    label: "the inn",
  });
});

test("title links are found and labels trimmed", () => {
  const [link] = findLinks("[[The Salt Road| road ]]");
  assert.deepEqual(link, { from: 0, to: 24, byId: false, target: "The Salt Road", label: "road" });
});

test("ids must be 26 Crockford base32 characters", () => {
  assert.equal(findLinks(`[[@${ID.slice(1)}]]`)[0]?.byId, false);
  assert.equal(findLinks(`[[@${ID.replace("a", "i")}]]`)[0]?.byId, false);
  assert.equal(findLinks(`[[@8${ID.slice(1)}]]`)[0]?.byId, false);
  assert.equal(findLinks(`[[@${ID.toUpperCase()}]]`)[0]?.byId, false);
});

test("malformed brackets are ignored", () => {
  assert.deepEqual(findLinks("[[open"), []);
  assert.deepEqual(findLinks("[[]]"), []);
  assert.deepEqual(findLinks("[[a|b|c]]"), []);
  assert.equal(findLinks("[[[Nested]]]")[0]?.target, "Nested");
});

test("link markup", () => {
  assert.equal(idLink(ID), `[[@${ID}]]`);
  assert.equal(titleLink(" Bad [name] | here "), "[[Bad name  here]]");
  assert.equal(cleanTitle("a]]b"), "ab");
});

test("TK is found only as an uppercase whole word", () => {
  assert.deepEqual(findTk("TK then TK."), [0, 8]);
  assert.deepEqual(findTk("TKO ATK tk éTK TK_ 2TK"), []);
  assert.deepEqual(findTk("(TK) «TK»"), [1, 6]);
});

test("comments span lines and an unclosed one runs to the end", () => {
  assert.deepEqual(findComments("a %%note%% b"), [[2, 10]]);
  assert.deepEqual(findComments("%%one\ntwo%% x %%three"), [
    [0, 11],
    [14, 21],
  ]);
  assert.deepEqual(findComments("%%%x%%"), [[0, 6]]);
  assert.deepEqual(findComments("no comments"), []);
});
