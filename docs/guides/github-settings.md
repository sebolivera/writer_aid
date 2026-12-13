# GitHub settings

Settings of the GitHub repository, set by hand. Most of them need a **public** repository on
GitHub Free; set them right after making it public, in this order.

```mermaid
flowchart LR
    P["Make public"] --> A["Actions"] --> R["Rulesets"] --> E["release environment"] --> S["Security"]
```

## 1. Actions (Settings → Actions → General)

- **Actions permissions**: *Allow sebolivera, and select non-sebolivera, actions*, with
  *Allow actions created by GitHub* ticked and this list:
  `taiki-e/install-action@*, Swatinem/rust-cache@*, pnpm/action-setup@*, android-actions/setup-android@*`.
- Tick **Require actions to be pinned to a full-length commit SHA** (all already are).
- **Fork pull request workflows**: *Require approval for all external contributors*.
- **Workflow permissions**: *Read repository contents* (the default), and leave
  *Allow GitHub Actions to create and approve pull requests* unticked.

A new action in a workflow fails until it is added to the list: that is intended.

## 2. Rulesets (Settings → Rules → Rulesets)

**`main`**: New branch ruleset, target *Default branch*, enforcement *Active*.

- Restrict deletions; block force pushes.
- Require a pull request before merging, 0 approvals (one maintainer).
- Require status checks to pass: `Hygiene`, `Dependencies`, `Clippy (native)`,
  `Clippy (wasm)`, `Docs`, `Test`, `Coverage`, `Android debug APK`.
- Bypass list: *Repository admin*, mode *Always*, for emergencies only; everything goes
  through pull requests, releases included ([releases](releases.md)).

**Tags `v*`**: New tag ruleset, target `refs/tags/v*`, enforcement *Active*.

- Restrict creations, updates and deletions; block force pushes.
- Bypass list: *Repository admin*, and the *GitHub Actions* app (so `tag-release.yml` can tag a
  merged release PR). A release still waits for your click in the `release` environment.

## 3. The `release` environment (Settings → Environments → release)

- Deployment branches and tags: *Selected*, tag rule `v*` (already set).
- **Required reviewers**: yourself. Each release then waits for one click in the Actions tab
  before the signing key is used.

## 4. Security (Settings → Code security)

- **Private vulnerability reporting**: on ([SECURITY.md](../../SECURITY.md) points to it).
- **Secret scanning** and **Push protection**: on.
- **Dependabot alerts**: on. **Dependabot security updates**: off (Renovate proposes fixes,
  see [dependency updates](dependency-updates.md)).

## 5. After the switch

- Delete old Actions artifacts if you like (they hold only builds of public code).
- Releases built from now on carry build attestations:
  `gh attestation verify <file> --repo trucs-et-machins/Writer-Aid`.
- About: description, and topics such as `writing`, `rust`, `tauri`, `leptos`, `android`,
  `linux`, `end-to-end-encryption`, `local-first`.
