# ADR 0022: Offline spelling with bundled Hunspell dictionaries

- **Status:** accepted (2026-12-12), for backlog item WB-36
- **Context:** English and French need underlines, suggestions in the editor's menu, Add to
  dictionary, a language per vault, no checks in links, code or addresses, no text leaving
  the device (ADR 0008), and no writing in plaintext on disk (golden rule 2).
- **Native spellcheck (`spellcheck` on the contenteditable) was checked first, and fails:**
  no web API gives script the misspellings or suggestions (nothing for our menu, no added
  words). WebKitGTK: off unless enabled on the web context, system dictionaries per context.
  WebView2 and WKWebView: the OS picks the language (`lang` ignored). Android: the
  keyboard's checker, near the caret, which may learn words (WB-08).
- **Decision:** dictionaries in `crates/ui/assets/dict/`, a small Hunspell-subset checker in
  `editor/src/spell/` (no new package): affixes, cross products, continuation classes, long
  and numeric flags, `NEEDAFFIX`, `FORBIDDENWORD`, `NOSUGGEST`, `REP`, `MAP`, `TRY`;
  hyphenated words by part; no compounds, so words with digits are skipped. Fetched lazily,
  once, from the app's own origin (the config refuses other addresses).
  - **Language:** Settings → Spelling, Off/English/French/Both (`EditorPrefs.spelling`,
    default English), in device settings, which sit in the vault's local folder: per vault
    and device. It holds no writing. The native checker is off while ours runs.
  - **Added words are writing** (often names from the book), so they live in the vault: one
    hidden page of kind `dictionary`, made on first add, words one per line after a header.
    Encrypted and synced like any page, with lineage. The word list is the **union** of every
    live dictionary page, so a conflict copy from two devices merges and no word is lost;
    Clear empties every copy. Hidden: not indexed, no titles, words or links derived, not in
    the wiki or loose ends (`wa_domain::is_hidden_kind`). The plain-text backup keeps it.
    An earlier draft kept them in `settings.json`, in plaintext: removed before release.
  - **Older builds:** no new key, folder or format; a kind is free text. 0.4.1 has 0.3.0's
    unknown-kind path, proven safe in [ADR 0017](0017-story-dates-and-calendar.md): it keeps
    the page and lists it in its wiki under `dictionary`, whose header asks to keep it.
- **Dictionaries** (data, unmodified, in Settings → Licenses): `en_US` SCOWL 2026-04-16
  (Fedora; SCOWL notice + Kuenning BSD), `en_GB` 1.18 (Fedora; LGPL-2.1, ISO-8859-1), `fr`
  Grammalecte "classique" 7.7 (MPL-2.0). `deny.toml` (crates) allows MPL-2.0; SCOWL's notice
  is permissive; LGPL-2.1 is fine for data read at run time: the files are their own source,
  replaceable, licence beside them. English accepts US and GB spellings alike.
- **Consequences:** +2.4 MB; French parses in about half a second, once. No grammar. A
  device on 0.4.1 shows the dictionary page in its wiki; trashing it there drops the words
  until restored.
- **Alternatives:** native spellcheck (above); `nspell`/`spellbook` (new dependencies); a
  cloud service (text leaves the device); an encrypted per-device file (not shared, and a
  second encrypted file layout for one word list).
