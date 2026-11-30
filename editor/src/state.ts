import { Facet, StateEffect, StateField } from "@codemirror/state";
import { EMPTY_TITLES, type Titles } from "./titles";

/** Sends an event (`type`, `data`) to the app. */
export type Emit = (type: string, data: string) => void;

const ignore: Emit = () => undefined;

/** The app's event callback for this editor. */
export const emitFacet = Facet.define<Emit, Emit>({
  combine: (values) => values[0] ?? ignore,
});

/** Replaces the known page titles. */
export const setTitlesEffect = StateEffect.define<Titles>();

/** The page titles known to this editor, for pills and `[[` suggestions. */
export const titlesField = StateField.define<Titles>({
  create: () => EMPTY_TITLES,
  update(titles, tr) {
    let next = titles;
    for (const effect of tr.effects) {
      if (effect.is(setTitlesEffect)) {
        next = effect.value;
      }
    }
    return next;
  },
});
