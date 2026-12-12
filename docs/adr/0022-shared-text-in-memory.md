# ADR 0022: Shared text waits in memory, never on disk

- **Status:** accepted (2026-12-12), for backlog item WB-03.
- **Context:** Quotes and links found in other apps should reach the Inbox from Android's
  share sheet, and a launcher shortcut should open a new capture. The vault is often locked
  when something is shared (it locks a minute after the app leaves the screen, at once with
  quick lock). A capture made while locked would need a key: the sealed inbox (WB-02, a
  public key in the vault) is not built yet, and nothing may be written in plain text.
- **Decision:**
  - `MainActivity` accepts `ACTION_SEND` for `text/*` (links come as text) and the shortcut's
    action `dev.writeraid.app.NEW_CAPTURE` (`res/xml/shortcuts.xml`). `SharedText` keeps the
    subject and text in memory (cut to 100 000 characters); intents relaunched from the recent
    apps list are ignored, so nothing is filed twice.
  - Rust takes them through the plugin `share` (`take`, Rust only: no capability). The UI
    sends `share.take` at start, each time the app comes back to the screen, and after an
    unlock. Unlocked: each text becomes a capture (`inbox.capture`). Locked: Rust holds it in
    RAM (`Zeroizing`, at most 50 texts) and files it right after the next unlock.
  - The lock screen says so: the text waits in memory only, and is lost if the app is closed
    before the unlock.
- **Consequences:**
  - Nothing shared is ever on disk unencrypted; Android may still keep the share intent in its
    own memory for a while.
  - Text shared just before Android kills the app in the background is lost. WB-02 will
    remove this limit by sealing captures to a vault public key.
  - Desktop: no share sheet; `share.take` reports nothing.
- **Alternatives:** an unencrypted queue file (forbidden plain text); encrypting with a
  key kept outside the vault (a key on disk next to the text protects nothing); refusing to
  share while locked (loses the quote).
