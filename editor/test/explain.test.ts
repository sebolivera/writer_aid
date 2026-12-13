import assert from "node:assert/strict";
import { test } from "node:test";
import { analyze } from "../src/lens/analyze";
import { issuesAt } from "../src/lens/explain";
import type { Language } from "../src/lens/words";

/** The card's lines for the first occurrence of `word` in `text`. */
function card(text: string, word: string, language: Language, nth = 0): string[] {
  let at = -1;
  for (let n = 0; n <= nth; n++) {
    at = text.indexOf(word, at + 1);
  }
  const found = issuesAt(analyze(text, language), at + 1, (a, b) => text.slice(a, b));
  return found ? found.issues.map((issue) => `${issue.title}: ${issue.detail}`) : [];
}

test("a repeated word says where it appears again, in words", () => {
  const text = "The glass was cold. She set the glass down.";
  assert.deepEqual(card(text, "glass", "en", 1), [
    "Repeated word: “glass” also appears 6 words earlier.",
  ]);
  assert.deepEqual(card(text, "glass", "en"), [
    "Repeated word: “glass” also appears 6 words later.",
  ]);
  assert.deepEqual(card("He walked home and kept walking.", "walking", "en"), [
    "Repeated word: “walking” also appears 4 words earlier, as “walked”.",
  ]);
});

test("a filter word says why it is marked", () => {
  assert.deepEqual(card("It seemed very late.", "seemed", "en"), [
    "Filter word: “seemed” often weakens the sentence.",
  ]);
});

test("a long sentence gives its length, on any word in it", () => {
  const long = `${Array.from({ length: 47 }, () => "ocean").join(" ")} ends.`;
  const lines = card(long, "ends", "en");
  assert.equal(lines.at(-1), "Long sentence: 48 words. Consider splitting it.");
  assert.deepEqual(card("A short one.", "short", "en"), [], "nothing marked, no card");
});

test("French text gets a French card", () => {
  assert.deepEqual(card("Il sembla hésiter.", "sembla", "fr"), [
    "Mot filtre: « sembla » affaiblit souvent la phrase.",
  ]);
  const text = "Elle regardait la mer. Il voulait regarder le ciel.";
  assert.deepEqual(card(text, "regarder", "fr"), [
    "Mot répété: « regarder » apparaît aussi 5 mots plus tôt, sous la forme « regardait ».",
  ]);
});
