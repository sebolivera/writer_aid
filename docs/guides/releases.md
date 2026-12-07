# Releases and going back to an older version

Every version is published on GitHub (Releases) and is **never deleted**, so if an update
ever cannot open your vault, you reinstall the version before it.

```mermaid
flowchart LR
    C["CHANGELOG: entries under Unreleased"] --> B["cargo xtask bump X.Y.Z"]
    B --> P["git push --atomic origin main vX.Y.Z"]
    P --> W["Release workflow"]
    W --> D["Linux, Windows, macOS packages"]
    W --> A["APK, signed with your key"]
    D & A --> R["GitHub release + SHA256SUMS + attestations"]
```

## What each file is for

| File | Who |
|---|---|
| `writer-aid-X.Y.Z.x86_64.rpm` / `.aarch64.rpm` | Fedora, Nobara (PC / ARM) |
| `writer-aid_X.Y.Z_amd64.deb` / `_arm64.deb` | Debian, Ubuntu, Mint (PC / ARM) |
| `writer-aid_X.Y.Z_amd64.AppImage` / `_arm64.AppImage` | Any other Linux from 2024 on (glibc 2.39) |
| `writer-aid_X.Y.Z_x64-setup.exe` | Windows 10 and 11: the installer to use |
| `writer-aid_X.Y.Z_x64.msi` | Windows, for admins who deploy MSI packages |
| `writer-aid_X.Y.Z_universal.dmg` | macOS 10.13 or newer, Intel and Apple silicon |
| `writer-aid-X.Y.Z.apk` | Android 10 or newer |
| `SHA256SUMS`, `writer-aid.cdx.json` | Checksums of every file; list of components (SBOM) |

Every package is attested (`gh attestation verify FILE --repo sebolivera/writer_aid`).
To try the packages before tagging: Actions → **Package check** → *Run workflow* (from
any branch; nothing signed or published; downloads kept 3 days).

## Install for friends

Windows and macOS builds are not signed with a paid certificate yet (WX-05), so each
system warns once, at the first start:

- **Windows**: run the `-setup.exe`. SmartScreen says "Windows protected your PC":
  choose **More info**, then **Run anyway**. A newer version installs over the old one.
- **macOS**: open the `.dmg`, drag Writer Aid into Applications, open it. macOS refuses
  ("cannot verify"): choose **Done**, then System Settings → **Privacy & Security** →
  scroll down → **Open Anyway** next to Writer Aid, and confirm with your password.
- **Linux AppImage**: `chmod +x writer-aid_*.AppImage`, then run it (no install needed).
- **Android**: see [Android](android.md).

Then connect Dropbox: [Dropbox setup](dropbox-setup.md).

## Make a release

1. List what changed under `## Unreleased` in `CHANGELOG.md` (lines starting with `- `).
2. `cargo xtask bump 0.2.0`: sets the version in `Cargo.toml`, `Cargo.lock` and
   `tauri.conf.json`, moves the changelog entries under `## 0.2.0 — <today>`, commits and tags.
3. `git push --atomic origin main v0.2.0` (the one direct push to `main`: the repository
   admin bypasses the `main` ruleset, see [GitHub settings](github-settings.md)). The workflow checks that the tag, versions and
   changelog agree, builds, signs, and publishes the release with the changelog section as notes.

A failed release: fix the cause, then release the next patch version; a tag is never moved.
`v0.1.0` (the first trialled build) has no release: `v0.1.1` is the same app.

## One-time setup (GitHub)

1. Settings → Environments → **New environment** `release`. Deployment branches and tags:
   *Selected* → tag rule `v*`. Required reviewer: yourself (each release waits for your OK).
2. Add the two secrets, from a terminal (`gh` prompts for the password; it never lands in
   your shell history):

```sh
base64 -w0 ~/keys/writer-aid.jks | gh secret set ANDROID_KEYSTORE_BASE64 --env release
gh secret set ANDROID_KEYSTORE_PASSWORD --env release
```

The workflow refuses an APK whose certificate is not the one pinned in `ANDROID_CERT_SHA256`
(`.github/workflows/release.yml`): the phone would refuse it as an update. A new key means a
new pin, and an uninstall on the phone.

## Go back on the desktop

Your vault stays where it is: only the app changes. Download the older version, check it,
then install it over the newer one.

```sh
gh release download v0.1.1 --pattern '*.rpm' --pattern SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify ./*.rpm --repo sebolivera/writer_aid   # releases built since it is public
sudo dnf downgrade ./*.rpm
```

- **Debian, Ubuntu**: `sudo apt install --allow-downgrades ./writer-aid_X.Y.Z_amd64.deb`.
- **AppImage**: run the older file instead of the newer one.
- **Windows**: run the older `-setup.exe` and let it remove the newer version first.
  Never tick **Delete the application data** in an uninstaller: that is this computer's
  copy of the vault (`%LOCALAPPDATA%\dev.writeraid.app`).
- **macOS**: open the older `.dmg` and drag Writer Aid into Applications, choosing
  **Replace** (the vault in `~/Library/Application Support/dev.writeraid.app` stays).

## Go back on the phone

Android never installs an older version over a newer one. Going back means uninstalling,
which **deletes the phone's copy** of the vault, so:

1. On the desktop: sync and check the chip says **Synced**.
2. On the phone: sync once more if it still opens; then uninstall Writer Aid.
3. `gh release download v0.1.1 --pattern '*.apk'`, then `adb install writer-aid-0.1.1.apk`.
4. Open it and choose **Join my existing vault**.

## Why an older version can still open the vault

- Each vault format lives in its own folder (`v2/`, later `v3/`…), locally and in Dropbox.
  A newer format never rewrites the older folder ([ADR 0014](../adr/0014-vault-format-2.md)).
- Golden fixtures of every released format must keep opening; CI refuses any change to them.
- Limit: after a newer format took over, the older version only sees the vault **as it was**
  when the newer one started. Keep a plaintext export before risky updates.
