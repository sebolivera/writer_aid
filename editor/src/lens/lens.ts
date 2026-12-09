import type { Extension } from "@codemirror/state";
import { showPanel } from "@codemirror/view";
import type { LensLanguage } from "./analyze";
import { lensPanel } from "./panel";
import { lensPlugin } from "./plugin";
import { lensTheme } from "./style";

/**
 * The edit lens: repeated words, filter words and sentence-length bars, plus a summary line.
 * Decorations only: it never changes the text.
 */
export function editLens(setting: LensLanguage): Extension {
  const plugin = lensPlugin(setting);
  return [plugin, lensTheme, showPanel.of(lensPanel(plugin, setting))];
}
