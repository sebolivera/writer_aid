# Dropbox setup

Sync through your own free Dropbox app, limited to one folder. No secret is stored (PKCE), no Dropbox client is needed. Do this once per account. Background: [ADR 0005](../adr/0005-pluggable-remotes-dropbox-first.md).

```mermaid
sequenceDiagram
    participant You
    participant App as Writer Aid
    participant DB as Dropbox
    You->>DB: create app in App Console
    You->>App: Settings, Sync: paste App key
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

## Connect Writer Aid

1. Open **Settings, Sync** and choose Dropbox.
2. Paste the App key and start. Your browser opens Dropbox.
3. Click **Allow**. Dropbox shows a code: paste it back into the app.
4. The sync chip should show "synced". Your encrypted files appear under `Apps/<your app name>/` with random names.

Repeat steps 1 to 3 on the phone with the same App key. The access token is stored per device, encrypted.

## Notes

| Topic | Fact |
|---|---|
| Revoke access | Dropbox, Settings, Connected apps, then your app; or delete the app |
| Free account | 2 GB; inactive accounts are deleted after 12 months, so keep an offline backup |
| Contents | Only ciphertext and random file names; Dropbox cannot read your writing |
| Tests | Never point tests at a real `Apps/` folder; the suite uses a fake server |
