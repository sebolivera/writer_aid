import assert from "node:assert/strict";
import { test } from "node:test";
import { DEFAULT_CONFIG, parseConfig } from "../src/config";
import { Debouncer } from "../src/debounce";
import { indexAtByte, utf8Length } from "../src/offsets";

test("UTF-8 lengths match TextEncoder", () => {
  const encoder = new TextEncoder();
  for (const text of ["", "abc", "café", "“quotes” — dash", "emoji 🙂 here", "日本語"]) {
    assert.equal(utf8Length(text), encoder.encode(text).length, text);
  }
  assert.equal(utf8Length("\ud800"), 3);
});

test("byte offsets round-trip to UTF-16 indices", () => {
  const text = "a“b🙂c";
  for (let index = 0; index <= text.length; index++) {
    if (index === 4) {
      continue;
    }
    assert.equal(indexAtByte(text, utf8Length(text.slice(0, index))), index);
  }
});

test("byte offsets inside a character or past the end are clamped", () => {
  assert.equal(indexAtByte("a“b", 2), 1);
  assert.equal(indexAtByte("a🙂", 3), 1);
  assert.equal(indexAtByte("abc", 99), 3);
  assert.equal(indexAtByte("abc", -5), 0);
});

test("config merges valid values and ignores the rest", () => {
  const config = parseConfig(
    '{"theme":"dark","font":"comic","fontSize":200,"focusMode":true,"typewriter":"yes","x":1}',
    DEFAULT_CONFIG,
  );
  assert.equal(config.theme, "dark");
  assert.equal(config.font, "serif");
  assert.equal(config.fontSize, 48);
  assert.equal(config.focusMode, true);
  assert.equal(config.typewriter, false);
  assert.deepEqual(parseConfig("not json", config), config);
  assert.deepEqual(parseConfig("[1,2]", DEFAULT_CONFIG), DEFAULT_CONFIG);
  assert.equal(parseConfig('{"editContext":false}', config).editContext, false);
});

test("the debouncer waits for a pause and honours the maximum wait", async () => {
  let runs = 0;
  const debouncer = new Debouncer(() => runs++, 30, 60);
  for (let step = 0; step < 6; step++) {
    debouncer.schedule();
    await new Promise((done) => setTimeout(done, 15));
  }
  assert.ok(runs >= 1, "max wait forces a run while requests keep coming");
  debouncer.schedule();
  debouncer.flush();
  const flushed = runs;
  debouncer.flush();
  assert.equal(runs, flushed, "flush without a pending run does nothing");
  debouncer.schedule();
  debouncer.cancel();
  await new Promise((done) => setTimeout(done, 50));
  assert.equal(runs, flushed, "cancel drops the pending run");
});
