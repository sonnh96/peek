import { invoke } from "@tauri-apps/api/core";

export type FlowSummary = {
  id: number;
  kind: "http" | "tunnel" | "ws";
  method: string;
  url: string;
  host: string;
  path: string;
  status: number | null;
  state: "pending" | "paused" | "done" | "error";
  paused: "request" | "response" | null;
  contentType: string | null;
  reqSize: number;
  resSize: number;
  startedAt: number;
  durationMs: number | null;
  error: string | null;
  mocked: boolean;
};

export type BodyView = {
  kind: "empty" | "text" | "image" | "binary";
  text: string | null;
  dataUrl: string | null;
  size: number;
  decodedSize: number;
  note: string | null;
};

export type Header = [string, string];
export type MessageView = { headers: Header[]; body: BodyView };
export type FlowDetail = { summary: FlowSummary; request: MessageView; response: MessageView | null };

export type Rule = {
  id: string;
  enabled: boolean;
  kind: "mock" | "breakpoint";
  pattern: string;
  method: string;
  status: number;
  contentType: string;
  headers: string;
  body: string;
  file: string;
  onRequest: boolean;
  onResponse: boolean;
};

export type Info = {
  port: number;
  recording: boolean;
  sslEnabled: boolean;
  systemProxy: boolean;
  caTrusted: boolean;
  caPath: string;
  localIp: string | null;
  bypass: string[];
  rules: Rule[];
  lang: string;
};

export type EditedMessage = {
  method?: string;
  url?: string;
  status?: number;
  headers: Header[];
  body: string | null;
};

export const api = {
  info: () => invoke<Info>("get_info"),
  listFlows: () => invoke<FlowSummary[]>("list_flows"),
  getFlow: (id: number) => invoke<FlowDetail | null>("get_flow", { id }),
  clear: () => invoke<void>("clear_flows"),
  setRecording: (on: boolean) => invoke<void>("set_recording", { on }),
  setSsl: (on: boolean) => invoke<void>("set_ssl", { on }),
  setPort: (port: number) => invoke<void>("set_port", { port }),
  setSystemProxy: (on: boolean) => invoke<void>("set_system_proxy", { on }),
  installCa: () => invoke<boolean>("install_ca"),
  setLang: (lang: string) => invoke<void>("set_lang", { lang }),
  retryHost: (host: string) => invoke<void>("retry_host", { host }),
  saveRules: (rules: Rule[]) => invoke<void>("save_rules", { rules }),
  setBypass: (hosts: string[]) => invoke<void>("set_bypass", { hosts }),
  resume: (id: number, abort: boolean, edit?: EditedMessage) =>
    invoke<boolean>("resume", { id, args: { abort, edit: edit ?? null } }),
  repeat: (id: number, edit?: EditedMessage) => invoke<number>("repeat", { id, edit: edit ?? null }),
};

export function newRule(partial: Partial<Rule>): Rule {
  return {
    id: crypto.randomUUID(),
    enabled: true,
    kind: "mock",
    pattern: "",
    method: "",
    status: 200,
    contentType: "application/json",
    headers: "",
    body: "",
    file: "",
    onRequest: true,
    onResponse: true,
    ...partial,
  };
}
