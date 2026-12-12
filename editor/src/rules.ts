import { syntaxTree } from "@codemirror/language";
import type { EditorState } from "@codemirror/state";

/** `[from, to)` of each horizontal rule (`---`, `***`, `___` alone on a line) in a range. */
export function findRules(
  state: EditorState,
  from = 0,
  to = state.doc.length,
): Array<[number, number]> {
  const rules: Array<[number, number]> = [];
  syntaxTree(state).iterate({
    from,
    to,
    enter: (node) => {
      if (node.name === "HorizontalRule") {
        rules.push([node.from, node.to]);
      }
    },
  });
  return rules;
}
