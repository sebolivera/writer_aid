# ADR 0005: Pluggable remotes, Dropbox App folder first

- **Status:** accepted (2026-11-28)
- **Context:** The writer wants free sync between a Linux desktop and an Android phone, with no server to run.
- **Decision:** The sync engine talks to a small `Remote` trait (list, get, put-if-revision). v0.1 ships a **Dropbox HTTP API** remote limited to an App folder (PKCE, no client secret, paste-the-code) and a **local folder** remote for Syncthing and similar. WebDAV (Koofr, Nextcloud) and S3 come in v0.2 (WB-09, WB-12). Setup: [Dropbox guide](../guides/dropbox-setup.md).
- **Consequences:**
  - No Dropbox client or Android storage permission needed; the API app should not use one of the three free device slots (secondary source).
  - Merge happens in the client: last writer wins per page, or keep a conflict copy. Works on every remote, because objects are never overwritten blindly.
  - Free Dropbox accounts are deleted after 12 months of inactivity: keep an offline backup.
- **Alternatives:** Google Drive (OAuth friction); Git hosting (history grows, policy drift); OpenDAL for everything (Dropbox backend needs a secret, overwrite-only).
- **Details:** [research](../research/2026-11-sync-crypto.md).
