# Security Policy

## Reporting a vulnerability

Please **do not** open a public GitHub issue for security problems.

Report vulnerabilities privately via
[GitHub Security Advisories](https://github.com/sonnh96/peek/security/advisories/new).
Include steps to reproduce, the affected version, and the potential impact.
You can expect an initial response within 7 days. Once a fix is released, the
issue will be disclosed publicly and credited to you (unless you prefer otherwise).

## Supported versions

Only the latest release receives security fixes.

| Version | Supported |
|---------|-----------|
| 0.1.x   | ✅        |

## Security model

Peek is a man-in-the-middle debugging proxy. By design it can read and modify
all traffic routed through it, including HTTPS. Keep the following in mind:

### Root CA

- On first run Peek generates a **unique root CA per machine** (valid for 10 years), stored in
  `~/Library/Application Support/dev.peek.app/`:
  - `peek-ca.pem` — the certificate
  - `peek-ca.key` — the private key (file mode `0600`)
- Anyone who obtains `peek-ca.key` can impersonate **any** HTTPS site to every device
  that trusts this CA. Never share, commit, or back it up to untrusted locations.
- If you suspect the key has leaked, quit Peek, delete both files, remove
  **"Peek"** from Keychain Access (and from any phone that installed it), then restart
  Peek to generate a new CA.
- Remove the CA from devices you no longer debug with
  (iOS: Settings → General → VPN & Device Management; Android: Settings → Security → Credentials).

### Network exposure

- The proxy listens on **all interfaces** (`0.0.0.0:8899`) so phones on the same
  network can connect. It has **no authentication**: anyone who can reach that port
  can use the proxy and their traffic will appear in Peek.
- Only run Peek on trusted networks, or block port `8899` with the macOS firewall
  when you are on public Wi‑Fi.

### Captured data

- Captured requests and responses (headers, cookies, tokens, bodies) are kept in
  memory and shown in the UI. Be careful when exporting cURL commands or sharing
  screenshots — they may contain credentials.

### System proxy

- When "capture this machine's traffic" is enabled, Peek changes the macOS system
  proxy via `networksetup` and reverts it on quit. If the app crashes, the proxy may
  remain set; turn it off in System Settings → Network → Details → Proxies.

### Unsigned builds

- Release builds are currently ad-hoc signed (no Apple Developer ID). Only install
  Peek from this repository's official releases, or build it yourself from source.
