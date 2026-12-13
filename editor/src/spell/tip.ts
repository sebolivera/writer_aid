import type { EditorView } from "@codemirror/view";
import { error } from "../colors";
import { emitFacet } from "../state";
import type { TipAction } from "../tip/card";
import type { TipSource } from "../tip/state";
import type { SpellLanguage } from "./load";
import { acceptWord, type Misspelling, misspellingAt, spellLanguage } from "./plugin";

/** Suggestions a card offers; the right-click menu offers more. */
const SHOWN = 3;

const NOT_IN: Readonly<Record<Exclude<SpellLanguage, "off">, string>> = {
  en: "Not in the English dictionary",
  fr: "Not in the French dictionary",
  both: "Not in the English or French dictionary",
};

/** Puts `text` in place of the misspelled word and keeps typing after it. */
export function replaceWord(view: EditorView, word: Misspelling, text: string): void {
  view.dispatch({
    changes: { from: word.from, to: word.to, insert: text },
    selection: { anchor: word.from + text.length },
    userEvent: "input.spelling",
  });
  view.focus();
}

/** Accepts the word here at once and asks the app to keep it in the vault's dictionary. */
export function addToDictionary(view: EditorView, word: Misspelling): void {
  acceptWord(view, word.text);
  view.state.facet(emitFacet)("add-word", word.text);
}

/** Every suggestion, then "Add to dictionary": the right-click menu's items. */
export function spellActions(view: EditorView, word: Misspelling, most = Infinity): TipAction[] {
  const fixes = word.suggestions.slice(0, most).map((text) => ({
    label: text,
    run: () => replaceWord(view, word, text),
    chip: true,
  }));
  return [...fixes, { label: "Add to dictionary", run: () => addToDictionary(view, word) }];
}

/** The card of a misspelled word: which dictionary, up to three fixes, Add to dictionary. */
export const spellTips: TipSource = {
  name: "spell",
  priority: 40,
  selector: ".cm-wa-misspelt",
  at(view, pos) {
    const word = misspellingAt(view, pos);
    const language = spellLanguage(view);
    if (!word || !language || language === "off") {
      return null;
    }
    return {
      from: word.from,
      to: word.to,
      key: `spell:${word.from}:${word.text}`,
      render: (shown) => ({
        sections: [
          {
            ink: error,
            heading: NOT_IN[language],
            body: word.suggestions.length === 0 ? ["No suggestions."] : [],
          },
        ],
        actions: spellActions(shown, word, SHOWN),
      }),
    };
  },
};
