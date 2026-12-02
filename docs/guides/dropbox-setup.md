# Dropbox setup

Sync through your own free Dropbox app, limited to one folder. No secret is stored (PKCE), no Dropbox client is needed. Create the Dropbox app once per account, then connect each device. Background: [ADR 0005](../adr/0005-pluggable-remotes-dropbox-first.md).

```mermaid
sequenceDiagram
    participant You
    participant App as Writer Aid
    participant DB as Dropbox
    You->>DB: create app in App Console
    You->>App: paste App key (Settings on the first device, Join on others)
    App->>You: opens Dropbox authorize page
    You->>DB: Allow
    DB-->>You: shows a code
    You->>App: paste the code
    App->>DB: exchange code (PKCE) for refresh token
```

## Create the app

1. Sign in at the [Dropbox App Console](https://www.dropbox.com/developers/apps) and click **Create app**.
2. Choose **Scoped access**.
3. Choose **App folder** (not Full Dropbox). Name it, for example, `writer-aid-yourname`.
4. Open the **Permissions** tab and tick `files.content.read`, `files.content.write` and `files.metadata.read`. Click **Submit**.
5. Open **Settings** and copy the **App key**. Ignore the App secret; the app never uses it.

Development status is enough for one user: never apply for production.

### Find the key of an app you already made

Sign in at the [App Console](https://www.dropbox.com/developers/apps), open **your app**, then the
**Settings** tab: the **App key** is there. Every device uses this same key, so do not create a
second app. In Writer Aid, **Where is my App key?** opens the console or copies its address. App
keys have only letters and digits. Writer Aid asks keyboards for no suggestions, but some
(Gboard among them) may still show them: check the key before linking.

## First device

Only the first device creates a vault.

1. Choose **Create a new vault** and keep the 24 recovery words safe.
2. Open **Settings, Sync**. Paste the App key and choose **Link Dropbox**. Your browser opens Dropbox.
3. Click **Allow**. Dropbox shows a code: paste it back and choose **Connect**.
4. Wait until the sync chip shows **Synced**. Your encrypted files are now under
   `Apps/<your app name>/` with random names.

## Every other device

Do not create a vault there. Do this only once the first device says **Synced**. The real
vault needs a release build on every device; on a phone, see [Android](android.md).

1. Choose **Join my existing vault**. Paste the **same** App key and choose **Link Dropbox**.
2. Click **Allow**, copy the code, go back to the app, paste it and choose **Connect**.
3. Keep the app open until it says **Vault found**. Then enter the passphrase of the first device.

A sign-in waits ten minutes for its code, even if the app locks: unlock, and it returns to the
code. **Back** and **Change App key** keep it too (**I have a code** returns to it).
**Open Dropbox again** starts a new sign-in: use the code from the newest page. If the browser
does not open, copy the address under **The browser did not open?**.

The access token is stored per device, encrypted with the vault key, at the first unlock.

| What you see | What to do |
|---|---|
| "There is no vault there yet" | Nothing was saved here. Sync the first device, check the App key, link again |
| **Finish joining** | **Try again**; if the app was closed meanwhile, link Dropbox again with the same key |
| The app closed, or ten minutes passed, while you were in the browser | Start again at step 1. A code works once, for the sign-in that asked for it |
| **Sync is paused to protect your writing** | Nothing was changed. Check that the Dropbox folder still has its files (Dropbox may restore deleted ones), or that the drive and sync folder are there. Leave everything else as it is, then **Sync now** |
| **Connect Dropbox again** in Settings, Sync | The app closed before the first unlock, or access was revoked: link with the same key |
| "Files of another vault" or "without its vault.json" | They were kept. Join that vault, or recover it with its 24 words |

**Stop joining** deletes no files: neither those that arrived nor those in Dropbox. Linking again in Settings compares
every file afresh: a page that differs from Dropbox keeps both versions, one as a conflict copy.

## Notes

| Topic | Fact |
|---|---|
| Revoke access | Dropbox, Settings, Connected apps, then your app; or delete the app |
| Free account | 2 GB; inactive accounts are deleted after 12 months, so keep an offline backup |
| Contents | Only ciphertext and random file names; Dropbox cannot read your writing |
| Tests | Never point tests at a real `Apps/` folder; the suite uses a fake server |
