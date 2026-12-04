# Peek

A minimal, Charles-style HTTP/HTTPS debugging proxy — Rust core (hyper + rustls + rcgen), Tauri 2 + React UI.

## Running

```bash
pnpm install
pnpm tauri dev          # development
```

## Building a DMG (universal: Apple Silicon + Intel)

```bash
rustup target add x86_64-apple-darwin          # one-time
PATH="$(dirname "$(rustup which cargo)"):$PATH" pnpm tauri build --target universal-apple-darwin
# → src-tauri/target/universal-apple-darwin/release/bundle/dmg/Peek_0.1.0_universal.dmg
```

The app is ad-hoc signed (no Apple Developer ID yet). On another machine, the first time you open it:
right-click Peek.app → Open, or System Settings → Privacy & Security → Open Anyway.
If macOS says "app is damaged": `xattr -cr /Applications/Peek.app`.

Languages: English / Tiếng Việt — switch from the right corner of the status bar or in Settings.

## Features

| | |
|---|---|
| HTTP/HTTPS capture | Proxy on port `8899`; decrypts HTTPS with a machine-local CA (generated on first run) |
| Capture this machine's traffic | One toggle to turn the macOS system proxy on/off; turned off automatically when the app quits |
| Mock | Return fake responses for a URL (typed body or loaded from a file = Map Local), CORS handled automatically |
| Breakpoint | Pause the request and/or response to edit, then continue or abort |
| Replay / Edit & resend / cURL | Right from the request detail view |
| Mobile devices | Point the Wi‑Fi proxy to `IP:8899`, open `http://peek.ssl` to install the certificate |

Hosts whose clients reject the certificate (SSL pinning) are automatically switched to tunneling on subsequent connections.
Shortcuts: `⌘K` filter · `↑↓` select · `⌘R` replay · `⌘⌫` delete · `Esc` close.

## Project structure

```
src-tauri/src/proxy/mod.rs       engine: forward, CONNECT/MITM, pipeline mock → breakpoint → upstream
src-tauri/src/proxy/ca.rs        root CA + per-host certificates (cached)
src-tauri/src/proxy/flow.rs      flow storage, gzip/br decompression for viewing
src-tauri/src/proxy/rules.rs     rules + wildcard matching
src-tauri/src/proxy/sysproxy.rs  networksetup (macOS)
src-tauri/src/lib.rs             Tauri commands, settings.json, 80ms event batching
src/                             React UI (virtualized list, detail, rules, settings)
```

The engine is independent of Tauri: `cargo run --example headless` runs the proxy without the UI.

## Current limitations

- Upstream and client connections use HTTP/1.1 (no HTTP/2 yet); WebSocket is forwarded only, frames are not recorded.
- SSE / video / files > 64MB are streamed through without storing the body.
- Automatic CA installation and system proxy: macOS only. Firefox uses its own certificate store.

## Security

Peek intercepts and decrypts traffic by design — treat it as a sensitive tool:

- **Root CA**: each machine gets its own CA, stored in `~/Library/Application Support/dev.peek.app/` (`peek-ca.key` is `0600`). Never share or commit the key; anyone holding it can impersonate any HTTPS site to devices that trust it.
- **Network exposure**: the proxy listens on `0.0.0.0:8899` without authentication so phones can connect. Use it only on trusted networks.
- **Captured data**: flows are kept in memory only, but may contain cookies, tokens and passwords — be careful when sharing cURL exports or screenshots.
- **Cleanup**: remove the "Peek" certificate from Keychain Access and from your phones when you no longer need it.

See [SECURITY.md](SECURITY.md) for the full security model and how to report a vulnerability privately.

## Contributing

Contributions are welcome! To get started:

1. Fork the repository and create a branch: `git checkout -b feature/my-change`
2. Make your changes and verify them with `pnpm tauri dev`
3. Run `cargo fmt` and `cargo clippy` in `src-tauri/`, and `pnpm build` for the frontend
4. Open a pull request describing what changed and why

Bug reports and feature requests are welcome via [GitHub Issues](https://github.com/sonnh96/peek/issues). For security issues, follow [SECURITY.md](SECURITY.md) instead.

## Contributors

- [SonNH](https://github.com/sonnh96) — author & maintainer

## License

[MIT](LICENSE) © 2026 SonNH
