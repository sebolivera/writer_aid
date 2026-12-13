import assert from "node:assert/strict";
import { test } from "node:test";
import { intersect } from "../src/tip/space";

test("cards stay in the text on screen: under the bar, inside the window", () => {
  const editor = { top: -400, bottom: 1800, left: 0, right: 412 };
  const page = { top: 68, bottom: 900, left: 0, right: 412 };
  const window = { top: 0, bottom: 915, left: 0, right: 412 };
  assert.deepEqual(intersect([editor, page, window]), {
    top: 76,
    bottom: 892,
    left: 8,
    right: 404,
  });
});

test("an editor scrolled out of sight gives an empty space, never a reversed one", () => {
  const space = intersect([
    { top: 1000, bottom: 1200, left: 0, right: 100 },
    { top: 0, bottom: 900, left: 0, right: 100 },
  ]);
  assert.ok(space.bottom >= space.top);
});

test("rects with getters only, as DOMRect has, count too", () => {
  class Box {
    get top(): number {
      return 10;
    }
    get bottom(): number {
      return 500;
    }
    get left(): number {
      return 0;
    }
    get right(): number {
      return 300;
    }
  }
  assert.deepEqual(intersect([new Box()], 0), { top: 10, bottom: 500, left: 0, right: 300 });
});
