# Peek

Proxy debug HTTP/HTTPS tối giản, kiểu Charles — lõi Rust (hyper + rustls + rcgen), UI Tauri 2 + React.

## Chạy

```bash
pnpm install
pnpm tauri dev          # phát triển
```

## Đóng gói DMG (universal: Apple Silicon + Intel)

```bash
rustup target add x86_64-apple-darwin          # một lần
PATH="$(dirname "$(rustup which cargo)"):$PATH" pnpm tauri build --target universal-apple-darwin
# → src-tauri/target/universal-apple-darwin/release/bundle/dmg/Peek_0.1.0_universal.dmg
```

App được ký ad-hoc (chưa có Apple Developer ID). Trên máy khác, lần đầu mở:
chuột phải Peek.app → Open, hoặc System Settings → Privacy & Security → Open Anyway.
Nếu báo "app is damaged": `xattr -cr /Applications/Peek.app`.

Ngôn ngữ: English / Tiếng Việt — đổi ở góc phải thanh trạng thái hoặc trong Cài đặt.

## Chức năng

| | |
|---|---|
| Ghi HTTP/HTTPS | Proxy cổng `8899`, giải mã HTTPS bằng CA riêng của máy (tự tạo lần đầu) |
| Bắt traffic máy này | Một công tắc bật/tắt proxy hệ thống macOS; tự tắt khi thoát app |
| Mock | Trả response giả cho URL (body gõ tay hoặc lấy từ file = Map Local), tự xử lý CORS |
| Breakpoint | Dừng request và/hoặc response để sửa rồi gửi tiếp hoặc huỷ |
| Gửi lại / Sửa & gửi / cURL | Ngay trên trang chi tiết request |
| Điện thoại | Trỏ proxy Wi‑Fi tới `IP:8899`, mở `http://peek.ssl` để cài chứng chỉ |

Host mà client từ chối chứng chỉ (SSL pinning) sẽ tự chuyển sang tunnel ở các lần sau.
Phím tắt: `⌘K` lọc · `↑↓` chọn · `⌘R` gửi lại · `⌘⌫` xoá · `Esc` đóng.

## Cấu trúc

```
src-tauri/src/proxy/mod.rs     engine: forward, CONNECT/MITM, pipeline mock → breakpoint → upstream
src-tauri/src/proxy/ca.rs      root CA + cert theo host (cache)
src-tauri/src/proxy/flow.rs    lưu flow, giải nén gzip/br để xem
src-tauri/src/proxy/rules.rs   rule + so khớp wildcard
src-tauri/src/proxy/sysproxy.rs  networksetup (macOS)
src-tauri/src/lib.rs           Tauri commands, settings.json, gom event 80ms
src/                           React UI (danh sách ảo hoá, chi tiết, quy tắc, cài đặt)
```

Engine độc lập với Tauri: `cargo run --example headless` chạy proxy không cần UI.

## Giới hạn hiện tại

- Upstream và client dùng HTTP/1.1 (chưa HTTP/2); WebSocket chỉ chuyển tiếp, chưa ghi frame.
- SSE / video / file > 64MB được stream thẳng, không lưu body.
- Tự cài CA và proxy hệ thống: chỉ macOS. Firefox dùng kho chứng chỉ riêng.
