import { useSyncExternalStore } from "react";

export type Lang = "en" | "vi";

const en = {
  "rec.on": "Recording",
  "rec.off": "Paused",
  "rec.tipOn": "Recording — click to pause",
  "rec.tipOff": "Paused — click to record",
  "sys.label": "Capture this Mac",
  "sys.tip": "Route all traffic of this Mac through Peek",
  "sys.toastOn": "Capturing this Mac's traffic",
  "sys.toastOff": "System proxy turned off",
  "search.ph": "Filter by URL, method, status…   ⌘K",
  "chip.all": "All",
  "chip.api": "API",
  "chip.errors": "Errors",
  "chip.paused": "Paused {n}",
  "btn.clear": "Clear",
  "btn.clearTip": "Clear list (⌘⌫)",
  "btn.rules": "Rules",
  "btn.settings": "Settings",
  "banner.ca": "🔒 Install the Peek certificate once to see HTTPS content.",
  "btn.installCa": "Install certificate",
  "toast.caOk": "Certificate installed ✓",
  "toast.caMaybe": "Installed — you may need to restart your browser",
  "toast.bpAdded": "Breakpoint added — resend the request to try it",
  "list.noMatch": "No requests match the filter",
  "list.tunnel": "Tunnel (not decrypted)",
  "list.tunnelErr": "Could not decrypt",
  "status.count": "{n} requests",
  "status.countOf": "{a} / {b} requests",
  "empty.title": "No requests yet",
  "empty.enable": "Turn this on to capture all HTTP/HTTPS from this Mac.",
  "empty.listening": "Peek is listening. Open a browser or app and requests will show up here.",
  "empty.phone": "Phone:",
  "empty.phoneText": "set the Wi‑Fi proxy to {addr}, then open {url}",
  "empty.terminal": "Terminal:",

  "d.paused": "⏸ Paused at the {phase} — edit, then press Continue",
  "d.phase.request": "request",
  "d.phase.response": "response",
  "d.continue": "Continue",
  "d.abort": "Abort request",
  "d.composeTitle": "Edit & resend",
  "d.send": "Send",
  "d.close": "Close",
  "d.err": "ERR",
  "d.copyUrl": "Copy URL",
  "d.copied": "Copied",
  "d.copiedUrl": "URL copied",
  "d.copiedCurl": "cURL command copied",
  "d.filterHost": "Filter by host",
  "d.resend": "↻ Resend",
  "d.resendTip": "Send again (⌘R)",
  "d.edit": "✎ Edit & send",
  "d.editTip": "Edit, then send again",
  "d.mockTip": "Fake the response for this URL",
  "d.bpTip": "Pause every time this URL is called",
  "d.retry": "Retry decrypting this host",
  "d.retryToast": "The next connection will try decrypting again",
  "d.waiting": "Waiting for response…",
  "d.noResponse": "No response",
  "d.query": "Query",
  "d.headers": "Headers",
  "d.body": "Body",

  "b.empty": "No content",
  "b.decoded": "{a} → {b} decompressed",
  "b.pretty": "Pretty",
  "b.raw": "Raw",
  "b.copy": "Copy",

  "e.binary": "(binary — kept as is)",

  "r.title": "Rules",
  "r.addMock": "+ Mock",
  "r.addBp": "+ Breakpoint",
  "r.hintMock": "returns a fake response for a URL (replaces Map Local / Rewrite).",
  "r.hintBp": "pauses the request/response so you can edit it before it goes on.",
  "r.hintTip": "Tip: select a request in the list and click “Mock” or “Breakpoint” to create one quickly.",
  "r.noUrl": "(no URL yet)",
  "r.edit": "Edit",
  "r.delete": "Delete",
  "r.mockTitle": "Mock response",
  "r.bpTitle": "Breakpoint",
  "r.urlPh": "api.example.com/users   or   *.example.com/v1/*",
  "r.urlHelp": "Without * it matches any URL containing this text. * matches anything.",
  "r.method": "Method",
  "r.any": "Any",
  "r.pauseReq": "Pause request",
  "r.pauseRes": "Pause response",
  "r.file": "Or take the body from a local file (Map Local)",
  "r.headers": "Extra headers (one per line)",
  "r.cors": "CORS is handled automatically so mocks work in the browser right away.",
  "r.cancel": "Cancel",
  "r.save": "Save",

  "s.title": "Settings",
  "s.lang": "Language",
  "s.cert": "HTTPS certificate",
  "s.certText": "To read HTTPS content, this machine must trust Peek's certificate. It is generated just for your machine and never leaves it.",
  "s.trusted": "✓ Trusted on this Mac",
  "s.notTrusted": "Not installed on this Mac",
  "s.openFile": "Show file",
  "s.decrypt": "Decrypt HTTPS",
  "s.bypass": "Don't decrypt these hosts (one per line, * supported)",
  "s.saveList": "Save list",
  "s.saved": "Saved",
  "s.devices": "Phones / other devices",
  "s.step1": "On the same Wi‑Fi, set a manual HTTP proxy:",
  "s.step2": "Open a browser on the device and go to {url} to install the certificate.",
  "s.port": "Proxy port",
  "s.apply": "Apply",
  "s.portToast": "Proxy is running on port {port}",
};

type Key = keyof typeof en;

const vi: Record<Key, string> = {
  "rec.on": "Đang ghi",
  "rec.off": "Tạm dừng",
  "rec.tipOn": "Đang ghi — bấm để tạm dừng",
  "rec.tipOff": "Đã tạm dừng — bấm để ghi",
  "sys.label": "Bắt traffic máy này",
  "sys.tip": "Chuyển toàn bộ traffic của máy này qua Peek",
  "sys.toastOn": "Đang bắt traffic của máy này",
  "sys.toastOff": "Đã tắt proxy hệ thống",
  "search.ph": "Lọc theo URL, method, status…   ⌘K",
  "chip.all": "Tất cả",
  "chip.api": "API",
  "chip.errors": "Lỗi",
  "chip.paused": "Đang dừng {n}",
  "btn.clear": "Xoá",
  "btn.clearTip": "Xoá danh sách (⌘⌫)",
  "btn.rules": "Quy tắc",
  "btn.settings": "Cài đặt",
  "banner.ca": "🔒 Cài chứng chỉ Peek một lần để xem được nội dung HTTPS.",
  "btn.installCa": "Cài chứng chỉ",
  "toast.caOk": "Đã cài chứng chỉ ✓",
  "toast.caMaybe": "Đã cài — có thể cần khởi động lại trình duyệt",
  "toast.bpAdded": "Đã thêm breakpoint — gửi lại request để thử",
  "list.noMatch": "Không có request nào khớp bộ lọc",
  "list.tunnel": "Tunnel (không giải mã)",
  "list.tunnelErr": "Không giải mã được",
  "status.count": "{n} request",
  "status.countOf": "{a} / {b} request",
  "empty.title": "Chưa có request nào",
  "empty.enable": "Bật để Peek bắt toàn bộ HTTP/HTTPS của máy này.",
  "empty.listening": "Peek đang lắng nghe. Mở trình duyệt hoặc ứng dụng để thấy request xuất hiện ở đây.",
  "empty.phone": "Điện thoại:",
  "empty.phoneText": "đặt proxy Wi‑Fi tới {addr}, rồi mở {url}",
  "empty.terminal": "Terminal:",

  "d.paused": "⏸ Đang dừng ở {phase} — sửa rồi bấm Tiếp tục",
  "d.phase.request": "request",
  "d.phase.response": "response",
  "d.continue": "Tiếp tục",
  "d.abort": "Huỷ request",
  "d.composeTitle": "Sửa & gửi lại",
  "d.send": "Gửi",
  "d.close": "Đóng",
  "d.err": "LỖI",
  "d.copyUrl": "Copy URL",
  "d.copied": "Đã copy",
  "d.copiedUrl": "Đã copy URL",
  "d.copiedCurl": "Đã copy lệnh cURL",
  "d.filterHost": "Lọc theo host",
  "d.resend": "↻ Gửi lại",
  "d.resendTip": "Gửi lại (⌘R)",
  "d.edit": "✎ Sửa & gửi",
  "d.editTip": "Sửa rồi gửi lại",
  "d.mockTip": "Giả lập response cho URL này",
  "d.bpTip": "Dừng lại mỗi khi gọi URL này",
  "d.retry": "Thử giải mã lại host này",
  "d.retryToast": "Lần kết nối tới sẽ thử giải mã lại",
  "d.waiting": "Đang chờ phản hồi…",
  "d.noResponse": "Không có response",
  "d.query": "Query",
  "d.headers": "Headers",
  "d.body": "Body",

  "b.empty": "Không có nội dung",
  "b.decoded": "{a} → {b} sau giải nén",
  "b.pretty": "Đẹp",
  "b.raw": "Gốc",
  "b.copy": "Copy",

  "e.binary": "(nhị phân — giữ nguyên)",

  "r.title": "Quy tắc",
  "r.addMock": "+ Mock",
  "r.addBp": "+ Breakpoint",
  "r.hintMock": "trả về response giả cho một URL (thay cho Map Local / Rewrite).",
  "r.hintBp": "dừng request/response lại để bạn sửa trước khi gửi đi.",
  "r.hintTip": "Mẹo: chọn một request trong danh sách rồi bấm “Mock” hoặc “Breakpoint” để tạo nhanh.",
  "r.noUrl": "(chưa có URL)",
  "r.edit": "Sửa",
  "r.delete": "Xoá",
  "r.mockTitle": "Mock response",
  "r.bpTitle": "Breakpoint",
  "r.urlPh": "api.example.com/users   hoặc   *.example.com/v1/*",
  "r.urlHelp": "Không có dấu * thì khớp mọi URL chứa chuỗi này. Dấu * thay cho bất kỳ ký tự nào.",
  "r.method": "Method",
  "r.any": "Tất cả",
  "r.pauseReq": "Dừng request",
  "r.pauseRes": "Dừng response",
  "r.file": "Hoặc lấy body từ file trên máy (Map Local)",
  "r.headers": "Header thêm (mỗi dòng một header)",
  "r.cors": "CORS được tự xử lý để mock dùng được ngay trong trình duyệt.",
  "r.cancel": "Huỷ",
  "r.save": "Lưu",

  "s.title": "Cài đặt",
  "s.lang": "Ngôn ngữ",
  "s.cert": "Chứng chỉ HTTPS",
  "s.certText": "Để đọc được nội dung HTTPS, máy cần tin chứng chỉ của Peek. Chứng chỉ được tạo riêng cho máy bạn và không rời khỏi máy.",
  "s.trusted": "✓ Đã tin cậy trên máy này",
  "s.notTrusted": "Chưa cài trên máy này",
  "s.openFile": "Mở file",
  "s.decrypt": "Giải mã HTTPS",
  "s.bypass": "Không giải mã các host sau (mỗi dòng một host, hỗ trợ *)",
  "s.saveList": "Lưu danh sách",
  "s.saved": "Đã lưu",
  "s.devices": "Điện thoại / thiết bị khác",
  "s.step1": "Cùng mạng Wi‑Fi, đặt HTTP Proxy thủ công:",
  "s.step2": "Mở trình duyệt trên thiết bị, vào {url} để tải và cài chứng chỉ.",
  "s.port": "Cổng proxy",
  "s.apply": "Áp dụng",
  "s.portToast": "Proxy đang chạy ở cổng {port}",
};

const dicts: Record<Lang, Record<Key, string>> = { en, vi };

let current: Lang = navigator.language.toLowerCase().startsWith("vi") ? "vi" : "en";
const listeners = new Set<() => void>();

export function setLang(l: Lang) {
  current = l;
  document.documentElement.lang = l;
  listeners.forEach((f) => f());
}
export function getLang(): Lang {
  return current;
}

/** Translate outside React (toasts built in callbacks use this too). */
export function t(key: Key, vars?: Record<string, string | number>): string {
  let s = dicts[current][key] ?? en[key];
  if (vars) for (const [k, v] of Object.entries(vars)) s = s.replace(`{${k}}`, String(v));
  return s;
}

/** Re-render on language change; returns the translator. */
export function useT() {
  useSyncExternalStore(
    (f) => {
      listeners.add(f);
      return () => listeners.delete(f);
    },
    () => current,
  );
  return t;
}
