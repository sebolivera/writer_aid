# Releases and going back to an older version

Every version is published on GitHub (Releases) and is **never deleted**, so if an update
ever cannot open your vault, you reinstall the version before it.

```mermaid
flowchart LR
    C["CHANGELOG: entries under Unreleased"] --> B["cargo xtask bump X.Y.Z"]
    B --> P["git push --atomic origin main vX.Y.Z"]
    P --> W["Release workflow"]
    W --> D["RPM + DEB"]
    W --> A["APK, signed with your key"]
    D & A --> R["GitHub release + SHA256SUMS + attestations"]
```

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

```sh
gh release download v0.1.1 --pattern '*.rpm' --pattern SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify ./*.rpm --repo sebolivera/writer_aid   # releases built since it is public
sudo dnf downgrade ./*.rpm
```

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
