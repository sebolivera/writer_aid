# Dropbox setup

Sync through Dropbox, limited to one folder (`Apps/<app name>/`). No secret is stored (PKCE),
no Dropbox client is needed. Background: [ADR 0005](../adr/0005-pluggable-remotes-dropbox-first.md).

Two paths:

1. **Everyone**: choose **Connect Dropbox**. Release builds carry the shared Writer Aid app.
2. **Advanced**: **Use my own Dropbox app**, or register the shared app (the owner, once).
   A build without a shared app (local dev, tests) always asks for an App key.

```mermaid
sequenceDiagram
    participant You
    participant App as Writer Aid
    participant DB as Dropbox
    You->>App: Connect Dropbox (or your own App key)
    App->>You: opens the Dropbox authorize page
    You->>DB: Allow
    DB-->>You: shows a code
    You->>App: paste the code
    App->>DB: exchange code (PKCE) for refresh token
```

## Connect (everyone)

**First device.** Only the first device creates a vault.

1. Choose **Create a new vault** and keep the 24 recovery words safe.
2. Open **Settings, Sync** and choose **Connect Dropbox**. Your browser opens Dropbox.
3. Click **Allow**. Dropbox shows a code: paste it back and choose **Connect**.
4. Wait until the sync chip shows **Synced**. Your files are now encrypted under
   `Apps/<app name>/` with random names.

**Every other device.** Do not create a vault there. Do this only once the first device
says **Synced**. The real vault needs a release build on every device; on a phone, see
[Android](android.md).

1. Choose **Join my existing vault**, then **Connect Dropbox**, signed in to the **same**
   Dropbox account. If the first device uses its own app, choose **Use my own Dropbox app**
   and paste the same App key.
2. Click **Allow**, copy the code, go back to the app, paste it and choose **Connect**.
3. Keep the app open until it says **Vault found**. Then enter the passphrase of the first device.

A sign-in waits ten minutes for its code, even if the app locks: unlock, and it returns to the
code. **Back** (or **Change App key**) keeps it too (**I have a code** returns to it).
**Open Dropbox again** starts a new sign-in: use the code from the newest page. If the browser
does not open, copy the address under **The browser did not open?**.

The access token is stored per device, encrypted with the vault key, at the first unlock.
A device keeps the app it was linked with: linking again uses the same one, never the shared
app in its place. Devices linked to your own app before an update keep working unchanged.

## Use your own Dropbox app (advanced)

Your own app gives you a folder no shared app key can reach. All devices must use the same app.

1. Sign in at the [Dropbox App Console](https://www.dropbox.com/developers/apps) and click **Create app**.
2. Choose **Scoped access**, then **App folder** (not Full Dropbox). Name it, for example, `writer-aid-yourname`.
3. Open **Permissions** and tick `files.metadata.read`, `files.content.read` and
   `files.content.write` (`account_info.read` is ticked already). Click **Submit**.
4. Open **Settings** and copy the **App key**. Ignore the App secret; the app never uses it.
5. In Writer Aid choose **Use my own Dropbox app**, paste the key and choose **Link Dropbox**.

Development status is enough for yourself: never apply for production. To find the key of an
app you already made, open it in the App Console, then the **Settings** tab. In Writer Aid,
**Where is my App key?** opens the console or copies its address. App keys have only letters
and digits. Some keyboards (Gboard among them) may still suggest words: check the key.

## Register the shared app (owner)

Done once by whoever publishes release builds. The key is public by design (PKCE, no secret).

1. In the [App Console](https://www.dropbox.com/developers/apps): **Create app**, **Scoped
   access**, **App folder**, name `Writer Aid` (users see this name, and the folder
   `Apps/Writer Aid/`).
2. **Permissions**: `account_info.read` (always on), `files.metadata.read`,
   `files.content.read`, `files.content.write`. Nothing else. **Submit**.
3. **Settings, OAuth 2**: leave **Redirect URIs** empty: the app asks for no redirect, so
   Dropbox shows the code to paste. Keep **Allow public clients (Implicit Grant & PKCE)** on
   **Allow**. Writer Aid asks for `token_access_type=offline` (a refresh token).
4. **Settings, Development users**: choose **Enable additional users**. Per Dropbox's console
   at time of writing (verify): a development app allows up to 500 users; only beyond that
   must you apply for production.
5. Copy the **App key**. In GitHub, **Settings, Secrets and variables, Actions, Variables**:
   add the repository *variable* (not a secret) `WA_DROPBOX_APP_KEY`.
6. The release workflow passes it to the build (`WA_DROPBOX_APP_KEY: ${{ vars.WA_DROPBOX_APP_KEY }}`
   in its top-level `env`). Locally: `WA_DROPBOX_APP_KEY=<key> cargo tauri build`.
   A key with anything but letters and digits fails the build; an empty one means none.

Changing the shared key later strands every device linked with the old one: they must link
again and land in the new app's folder. Keep the app.

## When something goes wrong

| What you see | What to do |
|---|---|
| "There is no vault there yet" | Nothing was saved here. Sync the first device; check the Dropbox account and app (shared or own key); link again |
| **Finish joining** | **Try again**; if the app was closed meanwhile, link Dropbox again the same way |
| The app closed, or ten minutes passed, while you were in the browser | Start again at step 1. A code works once, for the sign-in that asked for it |
| **Sync is paused to protect your writing** | Nothing was changed. Check that the Dropbox folder still has its files (Dropbox may restore deleted ones), or that the drive and sync folder are there. Leave everything else as it is, then **Sync now** |
| **Connect Dropbox again** in Settings, Sync | The app closed before the first unlock, or access was revoked: link again; the app keeps the same Dropbox app |
| "Files of another vault" or "without its vault.json" | They were kept. Join that vault, or recover it with its 24 words |

**Stop joining** deletes no files: neither those that arrived nor those in Dropbox. Linking again in Settings compares
every file afresh: a page that differs from Dropbox keeps both versions, one as a conflict copy.

## Notes

| Topic | Fact |
|---|---|
| Revoke access | Dropbox, Settings, Connected apps, then the app |
| Free account | 2 GB; inactive accounts are deleted after 12 months, so keep an offline backup |
| Contents | Only ciphertext and random file names; Dropbox and the app's owner cannot read your writing |
| Tests | Never point tests at a real `Apps/` folder; the suite uses a fake server |
