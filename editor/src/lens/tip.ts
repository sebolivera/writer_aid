import type { ViewPlugin } from "@codemirror/view";
import { error, secondary, tertiary } from "../colors";
import type { TipSource } from "../tip/state";
import type { Issue } from "./explain";
import type { LensView } from "./plugin";

const INKS: Readonly<Record<Issue["kind"], string>> = {
  repeat: tertiary,
  filter: secondary,
  long: error,
};

/** The lens card: what each mark at a spot is, in the page's language. */
export function lensTips(plugin: ViewPlugin<LensView>): TipSource {
  return {
    name: "lens",
    priority: 20,
    selector: ".cm-wa-repeat, .cm-wa-filter, .cm-wa-long",
    at(view, pos) {
      const found = view.plugin(plugin)?.found(pos);
      if (!found) {
        return null;
      }
      return {
        from: found.from,
        to: found.to,
        key: `lens:${found.key}`,
        below: found.below === true,
        render: () => ({
          sections: found.issues.map((issue) => ({
            ink: INKS[issue.kind],
            heading: issue.title,
            body: [issue.detail],
          })),
          actions: [],
        }),
      };
    },
  };
}
