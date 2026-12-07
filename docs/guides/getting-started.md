# Getting started (Fedora / Nobara)

Other distributions: the same steps, with your package manager's names for the libraries.

```mermaid
flowchart LR
    A["System packages"] --> B["cargo xtask setup"] --> C["cargo xtask demo"] --> D["cargo tauri dev"] --> E["Android emulator"]
```

Use synthetic data only. Never point a dev build at your real vault ([ADR 0009](../adr/0009-dev-vault-fence.md)).

## 1. System packages

```sh
sudo dnf install webkit2gtk4.1-devel gtk3-devel libappindicator-gtk3-devel \
  librsvg2-devel openssl-devel gcc clang pkgconf-pkg-config nodejs npm git
```

Rust comes from rustup; `rust-toolchain.toml` pins 1.100.0, so the first `cargo` call installs it.

## 2. Project setup

```sh
cargo xtask setup
```

Installs the pinned tools (`trunk`, `tauri-cli`, `wasm-bindgen-cli`, `cargo-deny`, `cargo-vet`, and so on) with `--locked --version`, adds the `wasm32-unknown-unknown` target and the editor's npm packages. Cargo refuses crates younger than 14 days ([ADR 0007](../adr/0007-dependency-policy.md)).

## 3. Run it

| Goal | Command |
|---|---|
| UI in a browser with demo data | `cargo xtask demo` |
| Desktop app (dev mode) | `cd crates/app && cargo tauri dev` |
| Quick check before a commit | `cargo xtask quick` |
| Everything CI runs | `cargo xtask ci` |
| Screenshots for review | `cargo xtask shots` |

## 4. Android emulator

1. Install Android Studio (or command-line tools): SDK Platform, Platform-Tools, Build-Tools, NDK (side by side) r28 or newer.
2. Export `JAVA_HOME` (Android Studio's JBR), `ANDROID_HOME`, `NDK_HOME`.
3. Add targets: `rustup target add aarch64-linux-android x86_64-linux-android`.
4. Create an emulator (Android 14 or newer, API 29+ is the floor) in Device Manager and start it.
5. `cargo xtask android build`, then `cargo xtask android install`.

Debug builds cannot open a real vault. For your phone, use `cargo xtask android release --ks PATH`, then `install-release`: [android guide](android.md).

## Troubleshooting

| Symptom | Fix |
|---|---|
| `webkit2gtk-4.1` not found | install `webkit2gtk4.1-devel` |
| wasm-bindgen version mismatch | rerun `cargo xtask setup`; CLI must match `Cargo.lock` |
| Cargo says a version is "too new" | wait for the 14 days or pick the older one; no exceptions without an ADR |
