import { history, historyKeymap, standardKeymap } from "@codemirror/commands";
import { markdownKeymap } from "@codemirror/lang-markdown";
import { search, searchKeymap } from "@codemirror/search";
import type { Extension } from "@codemirror/state";
import { EditorView, keymap, placeholder, type ViewUpdate } from "@codemirror/view";
import { formatKeys } from "./commands";
import { linkCompletion } from "./complete";
import type { Config } from "./config";
import { focusMode, typewriter } from "./focus";
import { markdownHighlighting } from "./highlight";
import { horizontalRules } from "./hr";
import { proseMarkdown } from "./language";
import { editLens } from "./lens/lens";
import { linkMenu } from "./linkmenu";
import { linkTips } from "./linktip";
import { markers } from "./marks";
import { peekField } from "./peek";
import { pills } from "./pills";
import { readMarksField, showReadMarks } from "./readmarks";
import { renderedMarkdown } from "./render/plugin";
import { frenchTypography, smartTypography } from "./smart";
import { spelling } from "./spell/plugin";
import { spellTips } from "./spell/tip";
import { type Emit, emitFacet } from "./state";
import { appearance, editorTheme } from "./theme";
import { editorTips } from "./tip/hover";
import { tipSources } from "./tip/state";

/** Space kept between the cursor and the edges when scrolling to it (above the thumb bar). */
export const caretMargin = { top: 24, bottom: 32 };

const margins = EditorView.scrollMargins.of(() => caretMargin);

const prose = EditorView.contentAttributes.of({
  autocorrect: "on",
  autocapitalize: "sentences",
  "aria-label": "Page text",
});

/** Extensions every editor has; `onUpdate` sees every view update. */
export function baseExtensions(emit: Emit, onUpdate: (update: ViewUpdate) => void): Extension {
  return [
    emitFacet.of(emit),
    proseMarkdown,
    markdownHighlighting,
    horizontalRules,
    history(),
    EditorView.lineWrapping,
    prose,
    margins,
    editorTheme,
    pills,
    linkMenu,
    editorTips(),
    peekField,
    tipSources.of(linkTips),
    markers,
    readMarksField,
    linkCompletion,
    search({ top: true }),
    keymap.of([
      ...formatKeys,
      ...markdownKeymap,
      ...historyKeymap,
      ...searchKeymap,
      ...standardKeymap,
    ]),
    EditorView.updateListener.of(onUpdate),
  ];
}

/** Extensions that follow the app's settings. */
export function configExtensions(config: Config): Extension {
  return [
    appearance(config),
    config.placeholder === "" ? [] : placeholder(config.placeholder),
    config.focusMode ? focusMode : [],
    config.typewriter ? typewriter : [],
    typography(config),
    config.lens ? editLens(config.lensLanguage) : [],
    config.rendered ? renderedMarkdown : [],
    spelling({
      language: config.spelling,
      words: config.spellWords,
      base: config.dictionaries,
    }),
    config.spelling === "off" ? [] : tipSources.of(spellTips),
    config.marks ? showReadMarks : [],
  ];
}

function typography(config: Config): Extension {
  switch (config.typography) {
    case "en":
      return smartTypography;
    case "fr":
      return frenchTypography;
    default:
      return [];
  }
}
