import type { EditorView, Rect } from "@codemirror/view";

/** Space kept between a card and the edges of the visible text, in pixels. */
const EDGE = 8;

/** The part every rect covers, shrunk by `edge` on each side. */
export function intersect(rects: readonly Rect[], edge = EDGE): Rect {
  const box = { top: -Infinity, bottom: Infinity, left: -Infinity, right: Infinity };
  for (const rect of rects) {
    box.top = Math.max(box.top, rect.top);
    box.bottom = Math.min(box.bottom, rect.bottom);
    box.left = Math.max(box.left, rect.left);
    box.right = Math.min(box.right, rect.right);
  }
  return {
    top: box.top + edge,
    bottom: Math.max(box.top + edge, box.bottom - edge),
    left: box.left + edge,
    right: Math.max(box.left + edge, box.right - edge),
  };
}

/**
 * Where cards may go: the text on screen. That is the editor, cut by every ancestor that
 * clips or scrolls it (the page under its sticky bar) and by the window. A card with no
 * room above its text goes below it, and never past the right edge.
 */
export function visibleSpace(view: EditorView): Rect {
  const rects: Rect[] = [
    view.scrollDOM.getBoundingClientRect(),
    { top: 0, left: 0, bottom: innerHeight, right: innerWidth },
  ];
  for (let at = view.dom.parentElement; at && at !== document.body; at = at.parentElement) {
    const style = getComputedStyle(at);
    if (style.overflowX !== "visible" || style.overflowY !== "visible") {
      rects.push(at.getBoundingClientRect());
    }
  }
  return intersect(rects);
}
