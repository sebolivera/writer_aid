# Install Writer Aid: a step-by-step guide for friends

No technical knowledge needed. To see the app first, open the [tour](../tour/index.html).
Everything is on the [Releases page](https://github.com/trucs-et-machins/Writer-Aid/releases):
open the newest release, then **Assets**, and pick your file (`X.Y.Z` is the version).

## 1. Download the right file

| Your system | File to download |
|---|---|
| Windows 10 or 11 | `writer-aid_X.Y.Z_x64-setup.exe` |
| macOS 10.13 or newer (Intel or Apple) | `writer-aid_X.Y.Z_universal.dmg` |
| Fedora, Nobara | `writer-aid-X.Y.Z.x86_64.rpm` (`.aarch64.rpm` on an ARM computer) |
| Debian, Ubuntu, Mint | `writer-aid_X.Y.Z_amd64.deb` (`_arm64.deb` on ARM) |
| Any other Linux (2024 or newer) | `writer-aid_X.Y.Z_amd64.AppImage` (`_arm64` on ARM) |
| Android 10 or newer | `writer-aid-X.Y.Z.apk` |

Not sure? Almost every PC is `x86_64`/`amd64`; ARM is mostly small boards and some laptops.

## 2. Install it

- **Windows**: double-click the `-setup.exe` and follow the installer.
- **macOS**: double-click the `.dmg`, drag **Writer Aid** onto **Applications**, then open
  it from Applications.
- **Fedora, Nobara**: double-click the `.rpm` (it opens Software), or in a terminal:
  `sudo dnf install ./writer-aid-*.rpm`.
- **Debian, Ubuntu**: double-click the `.deb`, or `sudo apt install ./writer-aid_*.deb`.
- **AppImage**: right-click → Properties → allow it to run as a program, or in a terminal
  `chmod +x writer-aid_*.AppImage`. Then double-click it. Nothing else to install.
- **Android**: download the `.apk` on the phone and tap it in the notification or in
  **Files**. Android asks to allow **Install unknown apps** for that browser or Files app:
  open **Settings**, turn it on, go back, tap **Install**.

## 3. The one-time warnings, and what to click

Writer Aid is a free hobby project. Windows, macOS and Android warn about apps that are
not signed with a paid certificate or sold through their store. Writer Aid is not signed
yet, so the warning appears once. It does not mean a virus was found.

| System | What you see | What to click |
|---|---|---|
| Windows | "Windows protected your PC" (SmartScreen) | **More info**, then **Run anyway** |
| macOS | "Apple could not verify Writer Aid…" | **Done**; then System Settings → **Privacy & Security** → scroll down → **Open Anyway** next to Writer Aid; confirm with your password |
| Android | "For your security, your phone is not allowed to install unknown apps" | **Settings** → allow from this source → back → **Install** |
| Android | Google Play Protect "unsafe app" or "app scan" | **More details** → **Install anyway** |

> **Optional: check your download.** Each release has a `SHA256SUMS` file: the
> fingerprints of every file. Put it next to your download, then in a terminal:
> `sha256sum --check --ignore-missing SHA256SUMS` (Linux),
> `shasum -a 256 -c --ignore-missing SHA256SUMS` (macOS), or on Windows
> `Get-FileHash .\writer-aid_*-setup.exe` and compare with the line in `SHA256SUMS`.
> "OK" (or the same number) means the file is exactly what was published.

## 4. First start: create your vault

Your vault is where all your writing lives, locked with your passphrase.

```mermaid
flowchart LR
    W["Welcome"] --> F{"First device?"}
    F -->|"yes"| C["Create a new vault: passphrase"] --> R["Write down 24 words"] --> S["Connect sync"]
    F -->|"no"| J["Join my existing vault"] --> P["Same Dropbox or folder"] --> U["Same passphrase"]
```

On your **first** device, under "This is my first device", choose **Create a new vault**:

1. **Choose a passphrase**: at least 4 words or 16 characters; a short sentence works well.
   You type it to open the app, on every device. Nobody can reset it, so pick one you
   will remember.
2. **Your 24 recovery words**: write them **on paper**, in order, and keep the paper
   somewhere safe. They are the only way back in if you forget the passphrase. Nobody
   can recover them for you, not even the author. Tick **I wrote them down**.

| | Passphrase | 24 recovery words |
|---|---|---|
| Used for | Opening the app, every day | Getting back in after forgetting the passphrase |
| Where to keep it | Your head | Paper, somewhere safe; never a photo or cloud note |
| If lost | Use the 24 words to choose a new one | Nothing lost while you know the passphrase |
| Both lost | The writing cannot be opened by anyone, ever | |

## 5. Connect sync (to write on several devices)

Open **Settings → Sync** on the first device.

- **Dropbox** (free account): choose **Connect Dropbox**. Your browser opens Dropbox:
  click **Allow**, copy the code it shows, paste it in Writer Aid, choose **Connect**.
  If the app asks for an **App key** instead, follow
  [use your own Dropbox app](dropbox-setup.md#use-your-own-dropbox-app-advanced).
- **A folder** (desktop only): pick a folder that another tool keeps in step between
  your computers, for example Syncthing.

Wait until the sync chip says **Synced**. More detail: [Dropbox setup](dropbox-setup.md).

## 6. Add your phone or another computer

Install the app there (steps 1 to 3). Make sure the first device says **Synced**. Then,
under "I already write on another device", choose **Join my existing vault**, never
**Create a new vault** (that would make a second, separate vault):

1. **With Dropbox**: sign in to the **same** Dropbox account, **Allow**, paste the code.
   **With a folder**: choose the same synced folder.
2. Keep the app open until it says **Vault found**, then enter your usual passphrase.

## 7. Safety basics

- Your writing is encrypted on your device before it is saved or synced. It is only ever
  readable inside the open app.
- Dropbox (or your folder) only stores locked files with random names: noise to anyone
  else, Dropbox included. No titles, no text.
- Keep the 24 words safe and private: whoever has them can open your vault.
- A [plain-text backup](plaintext-backup.md#for-the-writer) (Settings → Export) copies
  your writing into normal files. These files are **not encrypted**: keep them somewhere
  private, for example a USB stick in a drawer.
- More, for the curious: [what Writer Aid protects against](../security/threat-model.md).

## 8. Updating, and going back

- **Update**: download the newer file and install it the same way, over the old one.
  Your vault stays; on a phone the new APK installs over the old app.
- **Go back to an older version**: on a computer, see
  [go back on the desktop](releases.md#go-back-on-the-desktop); on a phone, read
  [go back on the phone](releases.md#go-back-on-the-phone) first, because it means
  uninstalling. Never tick "delete application data" when uninstalling.
- **Leave a device**: Settings → This device → **Forget this vault on this device**
  removes this device's copy and settings; the vault stays in Dropbox or your folder.
  Uninstalling alone keeps the vault on a computer (Linux keeps
  `~/.local/share/dev.writeraid.app`); a phone deletes it, and nothing is backed up.

## 9. Help

Ask on [GitHub issues](https://github.com/trucs-et-machins/Writer-Aid/issues), or report a
bug with the [bug form](https://github.com/trucs-et-machins/Writer-Aid/issues/new?template=bug.yml).
**Never paste writing, titles, your passphrase or the 24 words** in an issue: issues
are public.
