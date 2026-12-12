# ADR 0021: Offline spelling with bundled Hunspell dictionaries

- **Status:** accepted (2026-12-12), for backlog item WB-36
- **Context:** Writing in English and French needs underlines, suggestions in the editor's
  menu, Add to dictionary, a language per vault, no checking in links, code or addresses,
  and no text leaving the device (ADR 0008).
- **Native spellcheck (`spellcheck` on the contenteditable) was checked first, and fails:**
  - No web API exposes misspellings or suggestions to script: nothing for our menu, and no
    way to add words.
  - Linux WebKitGTK: off unless the app enables it on the web context; languages come from
    system Enchant/Hunspell packages that may be missing, set per context, never per page.
  - Windows WebView2, macOS WKWebView: the OS picks the language (`lang` is ignored).
  - Android WebView: the keyboard's checker, near the caret; it may learn words (WB-08).
- **Decision:** bundle dictionaries in `crates/ui/assets/dict/` and check with a small
  Hunspell-subset checker in `editor/src/spell/` (no new package):
  - Prefixes, suffixes, cross products, continuation classes, long and numeric flags,
    `NEEDAFFIX`, `FORBIDDENWORD`, `NOSUGGEST`, `REP`, `MAP`, `TRY`; hyphenated words checked
    by part; compounding is not, so words with digits are skipped.
  - Fetched lazily, once, from the app's own origin (the config refuses other addresses).
  - Settings → Spelling: Off, English, French or Both (`EditorPrefs.spelling`, default
    English). Device settings sit in the vault's local folder: per vault and per device, no
    vault-format change. The native checker is off while ours runs.
- **Dictionaries and licences** (data, shipped unmodified, listed in Settings → Licenses):

  | Files | Source | Licence |
  |---|---|---|
  | `en_US` | SCOWL, 2026-04-16 build (Fedora `hunspell-en-US`) | SCOWL notice (MIT-like) + Kuenning BSD for the affixes |
  | `en_GB` | en_GB 1.18 (Fedora `hunspell-en-GB`), ISO-8859-1 | LGPL-2.1 |
  | `fr` | Grammalecte "classique" 7.7 | MPL-2.0 |

  `deny.toml` (crates) allows MPL-2.0; the SCOWL notice is permissive; LGPL-2.1 is not on
  its list but is fine for data read at run time: the files are their own source, stay
  replaceable and carry their licence. English accepts US and GB spellings alike.
- **Consequences:**
  - +2.4 MB in the app; French parses in about half a second, once. No grammar or compounds.
  - "Add to dictionary" words are kept in `settings.json` on this device (not synced, not
    encrypted, removed by Forget this vault). **They can reveal names from the book.**
    Settings → Spelling shows how many and clears them.
- **Alternatives:** native spellcheck (above); `nspell`/`spellbook` (new dependencies); a
  cloud service (rejected: text leaves the device).
