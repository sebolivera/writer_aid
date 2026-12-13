import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { DEFAULT_CONFIG, parseConfig } from "../src/config";
import { affixEncoding, condition, parseAffixes, splitFlags } from "../src/spell/aff";
import { Dictionary } from "../src/spell/dictionary";
import { Speller } from "../src/spell/speller";
import { oneEdit, suggest } from "../src/spell/suggest";

const AFF = `SET UTF-8
TRY esiar
FLAG long
NOSUGGEST !!
REP 1
REP f ph
SFX Ss Y 2
SFX Ss 0 s [^sxzy]
SFX Ss y ies [^aeiou]y
PFX Un Y 1
PFX Un 0 un .
PFX L' Y 1
PFX L' 0 l' [aeiouh]
SFX Pl Y 1
SFX Pl 0 s/L' .
`;
const DIC = "5\nrock/SsUn\nfly/Ss\nphone\nhomme/Pl\nheck/!!\n";

function tiny(): Speller {
  return new Speller([new Dictionary(AFF, DIC)], ["Vantongeren"]);
}

test("flags, conditions and encodings are read as Hunspell writes them", () => {
  assert.deepEqual(splitFlags("SsUn", "long"), ["Ss", "Un"]);
  assert.deepEqual(splitFlags("AB", "char"), ["A", "B"]);
  assert.deepEqual(splitFlags("12,7", "num"), ["12", "7"]);
  assert.ok(condition("[^aeiou]y", true)?.test("fly"));
  assert.ok(!condition("[^aeiou]y", true)?.test("play"));
  assert.equal(condition(".", true), null);
  assert.equal(affixEncoding("SET ISO8859-1\n"), "ISO-8859-1");
  assert.equal(parseAffixes(AFF).suffixes.get("ies")?.[0]?.strip, "y");
});

test("words, suffixes, prefixes and both at once", () => {
  const speller = tiny();
  for (const word of ["rock", "rocks", "unrock", "unrocks", "flies", "phone", "Rock", "ROCKS"]) {
    assert.ok(speller.correct(word), word);
  }
  for (const word of ["rockes", "flys", "unfly", "rok", "rOCK"]) {
    assert.ok(!speller.correct(word), word);
  }
});

test("a suffix may allow an elision: l’hommes needs the plural to permit L'", () => {
  const speller = tiny();
  assert.ok(speller.correct("l’hommes"), "curly apostrophe");
  assert.ok(speller.correct("l'hommes"), "straight apostrophe");
  assert.ok(!speller.correct("l'homme"), "the bare word has no elision flag");
});

test("added words accept their possessive and elided forms", () => {
  const speller = tiny();
  for (const word of ["Vantongeren", "Vantongeren’s", "d’Vantongeren", "qu’Vantongeren"]) {
    assert.ok(speller.correct(word), word);
  }
  assert.ok(!speller.correct("Oyelaran"));
  speller.addWord("Oyelaran");
  assert.ok(speller.correct("Oyelaran"));
});

test("hyphenated words are right when every part is", () => {
  assert.ok(tiny().correct("rock-phone"));
  assert.ok(!tiny().correct("rock-fone"));
});

test("suggestions use the tables, one edit and the typed casing; never taboo words", () => {
  const speller = tiny();
  assert.deepEqual(suggest("fone", speller), ["phone"]);
  assert.deepEqual(suggest("Rokc", speller), ["Rock"]);
  assert.ok(!suggest("hecks", speller).includes("heck"));
  assert.ok(oneEdit("ab", "c").includes("ba"));
  assert.ok(oneEdit("ab", "c").includes("cab"));
});

function bundled(...names: string[]): Speller {
  const read = (name: string, ext: string): string => {
    const bytes = readFileSync(`../crates/ui/assets/dict/${name}.${ext}`);
    const encoding = affixEncoding(new TextDecoder("latin1").decode(bytes.subarray(0, 4096)));
    return new TextDecoder(encoding).decode(bytes);
  };
  return new Speller(
    names.map((name) => new Dictionary(read(name, "aff"), read(name, "dic"))),
    [],
  );
}

test("the bundled English dictionaries know both spellings and contractions", () => {
  const english = bundled("en_US", "en_GB");
  for (const word of ["colour", "color", "neighbour", "can’t", "carter's", "archives", "Iris"]) {
    assert.ok(english.correct(word), word);
  }
  for (const word of ["recieve", "teh", "archiv"]) {
    assert.ok(!english.correct(word), word);
  }
  assert.ok(suggest("recieve", english).includes("receive"));
});

test("the bundled French dictionary knows elisions, accents and conjugations", () => {
  const french = bundled("fr");
  for (const word of [
    "l’archive",
    "quelqu’un",
    "aujourd’hui",
    "commença",
    "entendit",
    "fenêtres",
  ]) {
    assert.ok(french.correct(word), word);
  }
  for (const word of ["fenetre", "archivee", "l’arhcive"]) {
    assert.ok(!french.correct(word), word);
  }
  assert.ok(suggest("fenetre", french).includes("fenêtre"));
});

test("the config takes a language, added words and only a local dictionary path", () => {
  const read = (json: string) => parseConfig(json, DEFAULT_CONFIG);
  const config = read('{"spelling":"both","spellWords":["Iris",3,""],"dictionaries":"https://x/"}');
  assert.equal(config.spelling, "both");
  assert.deepEqual(config.spellWords, ["Iris"]);
  assert.equal(config.dictionaries, "/assets/dict/");
  for (const path of ["//x.org/", "/a", "data:/x/"]) {
    assert.equal(read(JSON.stringify({ dictionaries: path })).dictionaries, "/assets/dict/");
  }
  assert.equal(read('{"dictionaries":"/d/"}').dictionaries, "/d/");
  assert.equal(read('{"spelling":"de"}').spelling, "off");
});
