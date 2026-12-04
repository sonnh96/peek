import { useState } from "react";
import { EditedMessage, MessageView } from "../api";
import { headersToText, textToHeaders } from "../util";
import { useT } from "../i18n";

type Props = {
  phase: "request" | "response";
  method?: string;
  url?: string;
  status?: number | null;
  message: MessageView;
  primary: string;
  secondary: string;
  onPrimary: (edit: EditedMessage) => void;
  onSecondary: () => void;
};

/** Edits a request or response as plain text: first line, headers, body. */
export function Editor(p: Props) {
  const t = useT();
  const [method, setMethod] = useState(p.method ?? "GET");
  const [url, setUrl] = useState(p.url ?? "");
  const [status, setStatus] = useState(String(p.status ?? 200));
  const [headers, setHeaders] = useState(headersToText(p.message.headers, ["content-length"]));
  const bodyEditable = p.message.body.kind === "text" || p.message.body.kind === "empty";
  const [body, setBody] = useState(p.message.body.text ?? "");

  const submit = () =>
    p.onPrimary({
      method: p.phase === "request" ? method : undefined,
      url: p.phase === "request" ? url : undefined,
      status: p.phase === "response" ? Number(status) || 200 : undefined,
      headers: textToHeaders(headers),
      body: bodyEditable ? body : null,
    });

  return (
    <div className="editor" onKeyDown={(e) => e.key === "Enter" && e.metaKey && submit()}>
      {p.phase === "request" ? (
        <div className="ed-line">
          <input className="ed-method" value={method} onChange={(e) => setMethod(e.target.value)} />
          <input className="ed-url" value={url} onChange={(e) => setUrl(e.target.value)} spellCheck={false} />
        </div>
      ) : (
        <div className="ed-line">
          <label>Status</label>
          <input className="ed-method" value={status} onChange={(e) => setStatus(e.target.value)} />
        </div>
      )}
      <label>Headers</label>
      <textarea className="ed-headers" value={headers} onChange={(e) => setHeaders(e.target.value)} spellCheck={false} />
      <label>Body {!bodyEditable && <span className="note">{t("e.binary")}</span>}</label>
      <textarea
        className="ed-body"
        value={bodyEditable ? body : "(binary)"}
        disabled={!bodyEditable}
        onChange={(e) => setBody(e.target.value)}
        spellCheck={false}
      />
      <div className="ed-actions">
        <button className="btn" onClick={p.onSecondary}>
          {p.secondary}
        </button>
        <button className="btn primary" onClick={submit}>
          {p.primary} <kbd>⌘↵</kbd>
        </button>
      </div>
    </div>
  );
}
