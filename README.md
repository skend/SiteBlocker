# SiteBlocker

A free, open-source, cross-platform desktop app (macOS, Windows, Linux) built with [Tauri](https://tauri.app/) that blocks websites across **all browsers** and lets you lock settings behind a password.

## Features

1. **System-wide website blocking:** Add URLs or domains (e.g. `youtube.com` or `https://reddit.com/r/all`) and click **Apply Changes** once to block them across Chrome, Safari, Firefox, Edge, Arc, and every other browser via the OS hosts file (automatically handles both `example.com` and `www.example.com`, IPv4 + IPv6, and flushes DNS).
2. **Password-protected settings:** Toggle password protection on to prevent adding/removing sites, pausing blocking, or disabling the password without entering it first. Enforced in the Rust backend using a salted SHA-256 hash.
3. **Opt-in auto-updates:** Optionally check GitHub Releases on launch (or click **Check Now**) to download, verify, and install signed updates in-place.

## Publishing a Release (GitHub Actions)

1. Add the private updater signing key as a GitHub repository secret named `TAURI_SIGNING_PRIVATE_KEY` (and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` if encrypted).
2. Bump the version in `package.json`, `src-tauri/tauri.conf.json`, and `src-tauri/Cargo.toml`.
3. Push a version tag:
   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```
4. GitHub Actions builds macOS (Apple Silicon & Intel), Windows, and Linux installers plus `latest.json` and creates a draft release. Publish the draft release to make it live for users and the in-app updater.

## Prerequisites

- [Node.js](https://nodejs.org/) (v20+)
- [Rust](https://rustup.rs/) (`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`)
- Platform-specific Tauri prerequisites: see [Tauri Prerequisites](https://v2.tauri.app/start/prerequisites/) (on macOS, Xcode Command Line Tools are sufficient).

## Development

```bash
npm install
npm run tauri dev
```

## Building a Release Binary

```bash
npm run tauri build
```

Built installers/bundles will be placed in `src-tauri/target/release/bundle/`.

## Running Rust Tests

```bash
cd src-tauri
cargo test
```

## Notes

- **Chrome Secure DNS:** If Chrome has **Use secure DNS** set to a custom DNS-over-HTTPS provider, it may bypass the system hosts file. Set **Chrome → Settings → Privacy and security → Security → Use secure DNS** to **Off** (or your current service provider).
- **Administrator Prompt:** Applying or removing blocks edits the system hosts file (`/etc/hosts` on macOS/Linux, `C:\Windows\System32\drivers\etc\hosts` on Windows), which triggers a native OS administrator prompt.

## License

MIT
