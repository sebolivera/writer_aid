import assert from "node:assert/strict";
import { test } from "node:test";
import { history, undo } from "@codemirror/commands";
import { EditorState } from "@codemirror/state";
import { frenchType, NBSP, THIN } from "../src/french";
import { typedSpecs } from "../src/smart";

/** Types `text` one character at a time after `start` and returns the resulting line. */
function typeOut(text: string, start = ""): string {
  let line = start;
  for (const char of text) {
    const edit = frenchType(line, char);
    line = edit ? line.slice(0, line.length - edit.back) + edit.insert : line + char;
  }
  return line;
}

const shown = (text: string): string => text.replaceAll(THIN, "_").replaceAll(NBSP, "~");

test("double quotes become guillemets with narrow no-break spaces inside", () => {
  assert.equal(shown(typeOut('Il dit "bonjour" et part.')), "Il dit «_bonjour_» et part.");
  assert.equal(shown(typeOut('"Oui"')), "«_Oui_»");
  assert.equal(shown(typeOut('("oui")')), "(«_oui_»)");
});

test("spaces typed inside guillemets are not doubled", () => {
  assert.equal(shown(typeOut('" oui "')), "«_oui_»");
  assert.equal(shown(typeOut('mot "')), "mot «_");
});

test("a narrow no-break space goes before ; ! ?", () => {
  assert.equal(shown(typeOut("Quoi? Non! Bon; voilà")), "Quoi_? Non_! Bon_; voilà");
  assert.equal(shown(typeOut("Quoi ? Non !")), "Quoi_? Non_!");
  assert.equal(shown(typeOut("Quoi ?!")), "Quoi_?!");
});

test("a no-break space goes before a colon", () => {
  assert.equal(shown(typeOut("Il dit: non")), "Il dit~: non");
  assert.equal(shown(typeOut("Il dit : non")), "Il dit~: non");
});

test("times, URLs and line starts keep their punctuation", () => {
  assert.equal(typeOut("à 10:30"), "à 10:30");
  assert.equal(typeOut("voir http://a.fr/b?c=d;e"), "voir http://a.fr/b?c=d;e");
  assert.equal(typeOut("voir https:"), "voir https:");
  assert.equal(typeOut("(mailto:x"), "(mailto:x");
  assert.equal(typeOut("www.a.fr/?q"), "www.a.fr/?q");
  assert.equal(frenchType("", "!"), null);
  assert.equal(frenchType("(", "?"), null);
});

test("apostrophes curl, dashes and dots work as in English", () => {
  assert.equal(typeOut("l'eau d'ici"), "l’eau d’ici");
  assert.equal(typeOut("attends--quoi..."), "attends—quoi…");
});

test("code spans being typed and plain typing are left alone", () => {
  assert.equal(typeOut('`a; "b"`'), '`a; "b"`');
  assert.equal(frenchType("Bonjour", " "), null);
  assert.equal(frenchType("", "a"), null);
});

test("several characters at once only curl apostrophes", () => {
  assert.deepEqual(frenchType("", "l'eau"), { back: 0, insert: "l’eau" });
  assert.equal(frenchType("", 'a "b"'), null);
});

test("an edit reaches back only over the typed space", () => {
  assert.deepEqual(frenchType("Quoi ", "?"), { back: 1, insert: `${THIN}?` });
  assert.deepEqual(frenchType("Quoi", "?"), { back: 0, insert: `${THIN}?` });
  assert.deepEqual(frenchType("« oui ", '"'), { back: 1, insert: `${THIN}»` });
});

test("one undo leaves the typed character", () => {
  let state = EditorState.create({ doc: "Quoi ", extensions: history() });
  const edit = frenchType("Quoi ", "?");
  assert.ok(edit);
  if (!edit) {
    return;
  }
  for (const spec of typedSpecs(5, 5, "?", edit)) {
    state = state.update(spec).state;
  }
  assert.equal(shown(state.doc.toString()), "Quoi_?");
  undo({ state, dispatch: (tr) => (state = tr.state) });
  assert.equal(state.doc.toString(), "Quoi ?");
  undo({ state, dispatch: (tr) => (state = tr.state) });
  assert.equal(state.doc.toString(), "Quoi ");
});
