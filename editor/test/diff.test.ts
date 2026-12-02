import assert from "node:assert/strict";
import { test } from "node:test";
import { changeBetween } from "../src/diff";

function apply(now: string, next: string): string {
  const { from, to, insert } = changeBetween(now, next);
  return now.slice(0, from) + insert + now.slice(to);
}

test("the change always gives exactly the new text", () => {
  const texts = [
    "",
    "a",
    "aa",
    "aaa",
    "ab",
    "bb",
    "aba",
    "abab",
    "one\ntwo",
    "one\n\ntwo",
    "😀",
    "😁",
  ];
  for (const now of texts) {
    for (const next of texts) {
      assert.equal(apply(now, next), next);
    }
  }
});

test("the same ends stay untouched", () => {
  assert.deepEqual(changeBetween("one two three", "one 2 three"), { from: 4, to: 7, insert: "2" });
});
