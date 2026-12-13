import type { Extension } from "@codemirror/state";
import { showPanel } from "@codemirror/view";
import { tipSources } from "../tip/state";
import type { LensLanguage } from "./analyze";
import { lensPanel } from "./panel";
import { lensPlugin } from "./plugin";
import { lensTheme } from "./style";
import { lensTips } from "./tip";

/**
 * The edit lens: repeated words, filter words and long sentences, a card saying what each
 * is, and a summary line. Decorations only: it never changes the text.
 */
export function editLens(setting: LensLanguage): Extension {
  const plugin = lensPlugin(setting);
  return [
    plugin,
    tipSources.of(lensTips(plugin)),
    lensTheme,
    showPanel.of(lensPanel(plugin, setting)),
  ];
}
