# editor — CodeMirror 6 island

The only TypeScript in Writer Aid. `pnpm run build` bundles `src/` into `dist/wa-editor.js`, an IIFE
that defines `globalThis.WaEditor`. `cargo xtask editor` copies it to `crates/ui/vendor/`; the UI
loads it with a classic `<script>` before the wasm calls it. No logging anywhere (`noConsole`).

## API (all arguments are numbers or strings)

| Call | Does |
|---|---|
| `mount(el, configJson, onEvent) → handle` | Creates an empty editor inside `el` |
| `setDoc(h, doc)` | Shows `doc` with a fresh undo history; drops pending events; same text is a no-op |
| `updateDoc(h, doc)` | Changes only what differs (`diff.ts`): cursor, scrolling and undo stay; after a sync |
| `getDoc(h) → string` | Full text (`""` for an unknown handle) |
| `setConfig(h, partialJson)` | Merges settings; invalid values are ignored |
| `setTitles(h, titlesJson)` | `[{id, title, kind, aliases}]`; order = suggestion order for an empty `[[` |
| `setMarks(h, marksJson)` | Reading marks `[{from, to, kind, note}]`, UTF-8 byte offsets of the current text |
| `setPeek(h, peekJson)` | Answers `peek`: `{id, title, kind, trashed, summary, excerpt}` (`PagePeek`) or `{id, gone: true}` |
| `showTip(h, source)` | Opens the first card of `spell`, `mark`, `lens` or `link` once one shows (demo screenshots) |
| `exec(h, name) → bool` | `undo redo emDash quotes italic bold tk link heading sceneBreak` |
| `focus(h)` | Focuses the text (opens the phone keyboard) |
| `setCursor(h, offset)` | Cursor to a UTF-8 byte offset, centered |
| `destroy(h)` | Removes the editor; pending events are dropped |

Config: `{theme: "light"|"dark", font: "serif"|"sans"|"mono", fontSize: 10–48 px, focusMode,
typewriter, typography: "en"|"fr"|"none", lens, lensLanguage: "auto"|"en"|"fr", rendered,
marks, draft, spelling: "off"|"en"|"fr"|"both", spellWords: [string], dictionaries: "/path/",
placeholder, editContext}`; defaults light, serif, 19, off, off, en, off, auto, on, on, off,
off, [], "/assets/dict/", "", true. `draft: true` (the Draft hat) drops the lens, spelling,
reading marks and every card (`aids` in `extensions.ts`) and keeps the WebView's checker off;
the other settings are kept, so `draft: false` brings back exactly what was set. `dictionaries` must be a path on the app's own origin; anything
else is ignored. `editContext: false` sets `EditorView.EDIT_CONTEXT = false` (Android IME
fallback) and rebuilds the view.

## Events: `onEvent(type, data)`

| Type | Data | When |
|---|---|---|
| `change` | full text | 400 ms after typing pauses, at least every 2 s, at once on blur or page hide |
| `cursor` | UTF-8 byte offset, as a string | 250 ms after the cursor settles |
| `open-link` | page id | tap or click on a pill |
| `create-link` | title | writer picked `Create “…”`; `[[Title]]` is already inserted |
| `open-url` | web or mail address | "Open link" in the link menu (right-click or long press on a link; also Copy link) |
| `add-word` | the word as written | "Add to dictionary" on a misspelled word; already accepted in this editor |
| `peek` | page id | a link's card opened; answer with `setPeek` (kept in memory, last 20) |

Before switching pages, save `getDoc(h)`, then call `setDoc`: a pending `change` is dropped,
never sent for the wrong page. Thumb-bar buttons should `preventDefault()` on `pointerdown`
so the editor keeps focus and the keyboard stays open.

## Binding from Rust

```rust
#[wasm_bindgen(js_namespace = WaEditor)]
extern "C" {
    fn mount(el: &HtmlElement, config_json: &str, on_event: &Closure<dyn FnMut(String, String)>) -> u32;
    #[wasm_bindgen(js_name = setDoc)]
    fn set_doc(handle: u32, doc: &str);
    #[wasm_bindgen(js_name = getDoc)]
    fn get_doc(handle: u32) -> String;
    fn exec(handle: u32, command: &str) -> bool;
    // setConfig, setTitles, focus, setCursor, destroy: same pattern.
}
```

Keep the `Closure` alive until `destroy`. Exceptions it throws are reported, not propagated.

## Behavior worth knowing

- Links: `[[@id]]` and `[[@id|label]]` show as pills with the current title (label wins); an
  unknown id shows a red "missing" pill. `[[Title]]` becomes a pill when a title or alias
  matches. A cursor strictly inside reveals the markup; Backspace right after a pill deletes it.
- `[[` suggests titles and aliases (fuzzy, accent-blind) and ends with `Create “…”`.
- Smart typography runs on typed input only, never on paste or inside code; undo reverts it.
  Quotes typed inside an IME word (Gboard apostrophes) are curled when composing ends.
- `typography: "fr"` (`french.ts`): `"` → `«` + U+202F after a space, a line start or `([{<`
  (or ` »` if a `«` on the line is still open), else U+202F + `»`; a space typed after `«`
  is dropped. U+202F (narrow no-break) before `; ! ?`, U+00A0 before `:`, replacing a typed
  space; none at a line start, after `([{<` or other punctuation, in `10:30`, `http:` or a word
  with `://` / `www.`. `'` → `’`; dashes and dots as in English. Mid-line ` ![` gets a space.
- Edit lens (`src/lens/`, `lens: true`), decorations only: content words repeated within 40
  words (light stem, no stop/filter words, no mid-sentence capitals) get a dotted underline;
  the chain under the pointer or cursor is filled. Filter words/phrases: dashed underline on
  a tint. Sentences over 30 words: a faint tint. Its card (`lens/tip.ts`) says what a mark
  is, in the page's language (`lens/explain.ts`): "Repeated word: “glass” also appears 6
  words earlier.", "Filter word: …", "Long sentence: 48 words."
  A bottom panel: language, legend, average, "longest" selects it. Reads
  the viewport ± 3000 characters 250 ms after typing or scrolling. Word lists:
  `lens/en.json`, `lens/fr.json` (`stop`, `filter`; phrases allowed). `auto` guesses from
  function words in the first 20 000 characters.
- Focus mode treats each line as a paragraph. `TK` and `%%comments%%` match `wa-domain` markers.
- Markdown is GFM without setext headings (`language.ts`): `---` under a line is a rule.
  Rules (`---`, `***`, `___`) are drawn as a line (`hr.ts`); the text shows with the cursor on it.
- Rendered Markdown (`src/render/`, `rendered: true`): `*`, `_`, `**`, `~~`, `#`, `>` and the
  brackets and address of `[text](url)` are hidden by empty replace decorations, except on
  every line a selection touches. Never inside `[[links]]` or on rules. Decorations only
  ([ADR 0021](../docs/adr/0021-rendered-markdown.md)): each layer is its own plugin and claims
  its own replaced ranges, so mark layers (lens, spelling, reading marks) stack freely.
- Spelling (`src/spell/`, [ADR 0022](../docs/adr/0022-offline-spelling.md)): bundled Hunspell
  dictionaries (`en` = `en_US` + `en_GB`, `fr`) fetched from `dictionaries` on first use and
  checked by our own Hunspell subset; wavy underline on the viewport ± 2000 characters, 300 ms
  after typing, not on the word being typed. Skips `[[links]]`, code, URLs, HTML, words with
  digits, single letters and `TK`. Its card (`spell/tip.ts`): "Not in the English
  dictionary" (or French, or both), up to three suggestions to click, "Add to dictionary".
  Right-click or long press: every suggestion, then "Add to dictionary" (`menu.ts` draws the
  menu for links and words). While on, the
  WebView's `spellcheck` is off; with `spelling: "off"` it is on, as before.
- Reading marks (`readmarks.ts`, parsing in `markspans.ts`): read-only mark decorations that
  map through edits (a mark whose text is deleted goes); `setDoc` drops them. Kept while
  `marks` is off. Per kind a line, never the lens's dotted or dashed ones nor spelling's wavy
  one: Fix above and below, Cut line-through, Check double, Idea overline, Good solid; the card
  shows the kind and the note.
- Cards (`src/tip/`): **one at a time, never a native `title`** (none anywhere in the editor).
  Sources register with `tipSources`; the highest priority wins: spelling 40 > reading marks
  30 > lens 20 > links 10 (`linktip.ts`). A card opens at once on the pointer (only over a
  source's decorated element), on a click or tap, or when the keys put the cursor in the
  range; it stays 300 ms after the pointer leaves, so the pointer can reach its buttons.
  Escape (wherever the focus is), typing or right-click close it. A card is a CodeMirror
  tooltip drawn by `tip/card.ts`: a small heading in the ink of what it explains, an
  optional title, body text, chip and text buttons; tokens only (`tip/style.ts`). Cards
  live in `document.body` (set at mount: the bundle loads in the head) and stay in the text
  on screen (`tip/space.ts`): the editor cut by every clipping ancestor, so under the page's
  sticky bar, and by the window; no room above flips a card below.
- Link cards: title, kind, then synopsis or first lines from `peek`; "Open". A trashed page
  says "In the trash", an unknown id "Page not found", an unmatched `[[Title]]` "No such page".
- Colors come only from `--md-sys-color-*` and the status/mark inks `--wa-color-*`
  (`colors.ts`), fonts from `--wa-font-*` (fallback: CSS system colors).

## Commands

`pnpm install --frozen-lockfile` · `pnpm run build` · `pnpm run check` (biome ci + tsc) ·
`pnpm run test` (esbuild + `node --test` on the DOM-free helpers) · open `demo.html` after a build.

## Updating pins safely

1. Pick a version at least 14 days old: `pnpm view <pkg> time --json`.
2. Set it exactly in `package.json` (no `^` or `~`), run `pnpm install`. `minimumReleaseAge`
   (20160 min) rejects anything younger, transitive packages included; `trustPolicy` rejects
   provenance downgrades. Never add `minimumReleaseAgeExclude` entries.
3. Run `build`, `check`, `test`, open `demo.html`, review the lockfile diff, commit both files.
4. A new package needs an ADR. Only esbuild may run install scripts (pnpm 11+ reads
   `allowBuilds`; `onlyBuiltDependencies` stays for pnpm 10).
