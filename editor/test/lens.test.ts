import assert from "node:assert/strict";
import { test } from "node:test";
import { analyze } from "../src/lens/analyze";
import { findFilters, findRepeats } from "../src/lens/detect";
import { guessLanguage } from "../src/lens/language";
import { stem } from "../src/lens/stem";
import { type Language, LEXICONS, mask, tokenize } from "../src/lens/words";

/** The words each detector marks in `text`. */
function repeated(text: string, language: Language): string[] {
  return findRepeats(tokenize(mask(text)), LEXICONS[language]).map((r) => text.slice(r.from, r.to));
}

function filtered(text: string, language: Language): string[] {
  return findFilters(mask(text), LEXICONS[language]).map((f) => text.slice(f.from, f.to));
}

test("a content word used again nearby is repeated, both uses", () => {
  assert.deepEqual(repeated("The lamp was cold. She lit the lamp again.", "en"), ["lamp", "lamp"]);
  assert.deepEqual(repeated("He walked home and kept walking.", "en"), ["walked", "walking"]);
});

test("stop words, short words and names are never repeated", () => {
  assert.deepEqual(repeated("The cat and the dog and the bird.", "en"), []);
  assert.deepEqual(repeated("She met Iris. Later, Iris left.", "en"), []);
  assert.deepEqual(repeated("Il est là et il est ici.", "fr"), []);
});

test("a repeat farther than the window is not counted", () => {
  const letters = "bcfhjkmpqvwxz";
  const filler = Array.from(
    { length: 45 },
    (_, n) => `zq${letters[n % 13]}${letters[(n / 13) | 0]}`,
  );
  const far = `lantern ${filler.join(" ")} lantern`;
  assert.deepEqual(repeated(far, "en"), []);
  const near = `lantern ${filler.slice(0, 30).join(" ")} lantern`;
  assert.deepEqual(repeated(near, "en"), ["lantern", "lantern"]);
});

test("a chain of repeats shares one group", () => {
  const text = "glass, glasses and more glass";
  const repeats = findRepeats(tokenize(text), LEXICONS.en);
  assert.equal(repeats.length, 3);
  assert.equal(new Set(repeats.map((r) => r.group)).size, 1);
});

test("French repeats see through elisions and verb endings", () => {
  assert.deepEqual(repeated("Elle regardait la mer. Il voulait regarder le ciel.", "fr"), [
    "regardait",
    "regarder",
  ]);
  assert.deepEqual(repeated("L’homme sourit. Cet homme-là", "fr"), ["L’homme", "homme"]);
});

test("English filter words and phrases are found, case-blind", () => {
  assert.deepEqual(filtered("She felt cold. Suddenly she began to run.", "en"), [
    "felt",
    "Suddenly",
    "began to",
  ]);
  assert.deepEqual(filtered("He could see that it was very late.", "en"), [
    "could see",
    "that",
    "very",
  ]);
  assert.deepEqual(filtered("A feltmaker, justly.", "en"), [], "whole words only");
});

test("French filter words and phrases are found, with either apostrophe", () => {
  assert.deepEqual(filtered("Il sembla hésiter. Soudain, il se mit à courir.", "fr"), [
    "sembla",
    "Soudain",
    "se mit à",
  ]);
  assert.deepEqual(filtered("Il y avait juste une lampe. C’était très calme.", "fr"), [
    "Il y avait",
    "juste",
    "C’était",
    "très",
  ]);
});

test("links, comments and code are not read", () => {
  assert.deepEqual(filtered("[[just a title]] %%very rough%% `really`", "en"), []);
  const analysis = analyze("A [[@01j9z3k7m2q4r8s6t0v5w1x3yb]] word.", "en");
  assert.equal(analysis.sentences[0]?.words, 2);
});

test("light stems match common forms", () => {
  for (const [a, b] of [
    ["walked", "walks"],
    ["running", "run"],
    ["stories", "story"],
    ["hoped", "hope"],
  ]) {
    assert.equal(stem(a ?? "", "en"), stem(b ?? "", "en"), `${a} ~ ${b}`);
  }
  for (const [a, b] of [
    ["regardait", "regardé"],
    ["petites", "petit"],
    ["maisons", "maison"],
  ]) {
    assert.equal(stem(a ?? "", "fr"), stem(b ?? "", "fr"), `${a} ~ ${b}`);
  }
});

test("the language is guessed from function words", () => {
  assert.equal(guessLanguage("The sea was coming back and she could hear it."), "en");
  assert.equal(guessLanguage("La mer revenait et elle l’entendait avant de la voir."), "fr");
  assert.equal(guessLanguage("Iris. Maren."), "en", "a tie is English");
  assert.equal(guessLanguage(""), "en");
});
