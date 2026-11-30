import assert from "node:assert/strict";
import { test } from "node:test";
import { curl, curlAll, smartType } from "../src/typography";

/** Types `text` one character at a time on an empty line and returns the resulting line. */
function typeOut(text: string): string {
  let line = "";
  for (const char of text) {
    const edit = smartType(line, char);
    line = edit ? line.slice(0, line.length - edit.back) + edit.insert : line + char;
  }
  return line;
}

test("double quotes open after spaces and close after words", () => {
  assert.equal(typeOut('She said "hello" twice.'), "She said “hello” twice.");
  assert.equal(typeOut('"Start'), "“Start");
  assert.equal(typeOut('("quoted")'), "(“quoted”)");
});

test("single quotes become apostrophes inside words", () => {
  assert.equal(typeOut("don't"), "don’t");
  assert.equal(typeOut("'tis 'quoted'"), "‘tis ‘quoted’");
  assert.equal(typeOut("the '90s"), "the ’90s");
});

test("nested quotes alternate", () => {
  assert.equal(typeOut("\"He said 'no'\""), "“He said ‘no’”");
  assert.equal(curl("'", "“"), "‘");
  assert.equal(curl('"', "‘"), "“");
});

test("a closing quote follows an interrupting dash", () => {
  assert.equal(typeOut('"I was--"'), "“I was—”");
});

test("two hyphens make an em dash, three stay a rule", () => {
  assert.equal(typeOut("wait--what"), "wait—what");
  assert.equal(typeOut("---"), "---");
  assert.equal(typeOut("  --"), "  —");
  assert.equal(typeOut("<!--"), "<!--");
});

test("three dots make an ellipsis", () => {
  assert.equal(typeOut("Well..."), "Well…");
  assert.equal(typeOut("Well...."), "Well….");
});

test("code spans being typed are left alone", () => {
  assert.equal(typeOut("`a 'b' --` 'c'"), "`a 'b' --` \u2018c\u2019");
});

test("plain typing is left alone", () => {
  assert.equal(smartType("Hello", " "), null);
  assert.equal(smartType("", "a"), null);
  assert.equal(smartType("a-", "b"), null);
});

test("an edit reaches back only as far as needed", () => {
  assert.deepEqual(smartType("wait-", "-"), { back: 1, insert: "—" });
  assert.deepEqual(smartType("Well..", "."), { back: 2, insert: "…" });
  assert.deepEqual(smartType("say ", '"'), { back: 0, insert: "“" });
});

test("curlAll keeps the length", () => {
  const text = "it's \"fine\" 'really'";
  const curled = curlAll("", text);
  assert.equal(curled.length, text.length);
  assert.equal(curled, "it’s “fine” ‘really’");
  assert.equal(curlAll("\n", "'a'"), "‘a’");
});
