import { FlowDetail, FlowSummary, Header } from "./api";

export function fmtSize(n: number): string {
  if (!n) return "–";
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(n < 10240 ? 1 : 0)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}

export function fmtMs(ms: number | null): string {
  if (ms == null) return "";
  if (ms < 1000) return `${ms} ms`;
  return `${(ms / 1000).toFixed(ms < 10000 ? 2 : 1)} s`;
}

export function fmtTime(t: number): string {
  const d = new Date(t);
  return d.toLocaleTimeString([], { hour12: false }) + "." + String(d.getMilliseconds()).padStart(3, "0");
}

export type Tone = "ok" | "redirect" | "warn" | "bad" | "pending" | "paused" | "muted";

export function tone(s: FlowSummary): Tone {
  if (s.state === "paused") return "paused";
  if (s.state === "error") return "bad";
  if (s.kind === "tunnel") return "muted";
  if (s.status == null) return "pending";
  if (s.status >= 500) return "bad";
  if (s.status >= 400) return "warn";
  if (s.status >= 300) return "redirect";
  return "ok";
}

/** Short, human type label from the content type. */
export function typeLabel(ct: string | null): string {
  if (!ct) return "";
  if (ct.includes("json")) return "JSON";
  if (ct.includes("html")) return "HTML";
  if (ct.includes("javascript")) return "JS";
  if (ct.includes("css")) return "CSS";
  if (ct.startsWith("image/")) return "Image";
  if (ct.includes("font")) return "Font";
  if (ct.includes("xml")) return "XML";
  if (ct.startsWith("text/")) return "Text";
  if (ct.startsWith("video/") || ct.startsWith("audio/")) return "Media";
  return ct.split("/").pop() ?? "";
}

export function header(h: Header[], name: string): string | undefined {
  return h.find(([k]) => k.toLowerCase() === name.toLowerCase())?.[1];
}

export function headersToText(h: Header[], skip: string[] = []): string {
  const s = skip.map((x) => x.toLowerCase());
  return h
    .filter(([k]) => !s.includes(k.toLowerCase()))
    .map(([k, v]) => `${k}: ${v}`)
    .join("\n");
}

export function textToHeaders(t: string): Header[] {
  return t
    .split("\n")
    .map((l) => {
      const i = l.indexOf(":");
      return i > 0 ? ([l.slice(0, i).trim(), l.slice(i + 1).trim()] as Header) : null;
    })
    .filter((x): x is Header => !!x && !!x[0]);
}

const shq = (s: string) => `'${s.replace(/'/g, `'\\''`)}'`;

export function toCurl(d: FlowDetail): string {
  const s = d.summary;
  const parts = ["curl"];
  if (s.method !== "GET") parts.push("-X", s.method);
  parts.push(shq(s.url));
  let compressed = false;
  for (const [k, v] of d.request.headers) {
    const kl = k.toLowerCase();
    if (kl === "host" || kl === "content-length" || kl === "connection" || kl === "proxy-connection") continue;
    if (kl === "accept-encoding") {
      compressed = true;
      continue;
    }
    parts.push("-H", shq(`${k}: ${v}`));
  }
  if (compressed) parts.push("--compressed");
  const b = d.request.body;
  if (b.kind === "text" && b.text) parts.push("--data-raw", shq(b.text));
  return parts.join(" \\\n  ");
}

export function urlWithoutQuery(url: string): string {
  const i = url.indexOf("?");
  return i >= 0 ? url.slice(0, i) : url;
}

export function stripScheme(url: string): string {
  return url.replace(/^[a-z]+:\/\//i, "");
}

export function queryParams(url: string): Header[] {
  try {
    const u = new URL(url);
    return [...u.searchParams.entries()];
  } catch {
    return [];
  }
}

/** Tokenize pretty JSON into highlighted HTML (escaped). */
export function highlightJson(src: string): string {
  const esc = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  return esc(src).replace(
    /("(?:\\u[a-fA-F0-9]{4}|\\[^u]|[^\\"])*"(\s*:)?|\b(?:true|false|null)\b|-?\d+(?:\.\d*)?(?:[eE][+-]?\d+)?)/g,
    (m) => {
      let cls = "j-num";
      if (m.startsWith('"')) cls = m.trimEnd().endsWith(":") ? "j-key" : "j-str";
      else if (m === "true" || m === "false") cls = "j-bool";
      else if (m === "null") cls = "j-null";
      return `<span class="${cls}">${m}</span>`;
    },
  );
}

export function tryPrettyJson(text: string): string | null {
  const t = text.trim();
  if (!(t.startsWith("{") || t.startsWith("["))) return null;
  try {
    return JSON.stringify(JSON.parse(t), null, 2);
  } catch {
    return null;
  }
}
