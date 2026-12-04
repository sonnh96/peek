import { useEffect, useState } from "react";
import { api, EditedMessage, FlowDetail as Detail, FlowSummary, Header } from "../api";
import { fmtMs, fmtSize, fmtTime, queryParams, toCurl, tone } from "../util";
import { BodyView } from "./BodyView";
import { Editor } from "./Editor";
import { useT } from "../i18n";

type Props = {
  summary: FlowSummary;
  toast: (msg: string) => void;
  onSelect: (id: number) => void;
  onMock: (d: Detail) => void;
  onBreakpoint: (d: Detail) => void;
  onFilter: (q: string) => void;
};

export function FlowDetail({ summary, toast, onSelect, onMock, onBreakpoint, onFilter }: Props) {
  const t = useT();
  const [d, setD] = useState<Detail | null>(null);
  const [tab, setTab] = useState<"response" | "request">("response");
  const [composing, setComposing] = useState(false);

  const s = summary;
  useEffect(() => {
    let alive = true;
    api.getFlow(s.id).then((x) => alive && setD(x));
    return () => {
      alive = false;
    };
  }, [s.id, s.state, s.status, s.paused, s.resSize]);

  useEffect(() => setComposing(false), [s.id]);

  // Paused at a response breakpoint → show the response tab.
  useEffect(() => {
    if (s.paused === "response") setTab("response");
    if (s.paused === "request") setTab("request");
  }, [s.paused, s.id]);

  const copy = (text: string, what = t("d.copied")) => {
    navigator.clipboard.writeText(text);
    toast(what);
  };

  const repeat = async (edit?: EditedMessage) => {
    try {
      const id = await api.repeat(s.id, edit);
      setComposing(false);
      onSelect(id);
    } catch (e) {
      toast(String(e));
    }
  };

  if (!d) return <div className="detail" />;

  const isTunnel = s.kind === "tunnel";
  const tn = tone(s);

  // ---- breakpoint editor
  if (s.state === "paused" && s.paused) {
    const phase = s.paused;
    const msg = phase === "request" ? d.request : d.response;
    return (
      <div className="detail">
        <div className="paused-banner">
          {t("d.paused", { phase: t(phase === "request" ? "d.phase.request" : "d.phase.response") })}
        </div>
        <div className="detail-scroll">
          {msg && (
            <Editor
              key={`${s.id}-${phase}`}
              phase={phase}
              method={s.method}
              url={s.url}
              status={s.status}
              message={msg}
              primary={t("d.continue")}
              secondary={t("d.abort")}
              onPrimary={(edit) => api.resume(s.id, false, edit)}
              onSecondary={() => api.resume(s.id, true)}
            />
          )}
        </div>
      </div>
    );
  }

  if (composing) {
    return (
      <div className="detail">
        <div className="detail-head">
          <div className="dh-title">{t("d.composeTitle")}</div>
        </div>
        <div className="detail-scroll">
          <Editor
            phase="request"
            method={s.method}
            url={s.url}
            message={d.request}
            primary={t("d.send")}
            secondary={t("d.close")}
            onPrimary={(edit) => repeat(edit)}
            onSecondary={() => setComposing(false)}
          />
        </div>
      </div>
    );
  }

  const msg = tab === "response" ? d.response : d.request;
  const params = tab === "request" ? queryParams(s.url) : [];

  return (
    <div className="detail">
      <div className="detail-head">
        <div className="dh-url">
          <span className={`badge tone-${tn}`}>
            {isTunnel ? "TUNNEL" : s.state === "error" ? t("d.err") : (s.status ?? "…")}
          </span>
          <span className="dh-method">{s.method}</span>
          <span className="dh-link" title={t("d.copyUrl")} onClick={() => copy(s.url, t("d.copiedUrl"))}>
            {s.url}
          </span>
        </div>
        <div className="dh-meta">
          <span>{fmtTime(s.startedAt)}</span>
          {s.durationMs != null && <span>{fmtMs(s.durationMs)}</span>}
          <span>
            ↑ {fmtSize(s.reqSize)} · ↓ {fmtSize(s.resSize)}
          </span>
          {s.mocked && <span className="pill pill-mock">mock</span>}
          <span className="link" onClick={() => onFilter(s.host)}>
            {t("d.filterHost")}
          </span>
        </div>
        {!isTunnel && (
          <div className="actions">
            <button className="btn" onClick={() => repeat()} title={t("d.resendTip")}>
              {t("d.resend")}
            </button>
            <button className="btn" onClick={() => setComposing(true)} title={t("d.editTip")}>
              {t("d.edit")}
            </button>
            <button className="btn" onClick={() => copy(toCurl(d), t("d.copiedCurl"))}>
              ⧉ cURL
            </button>
            <button className="btn" onClick={() => onMock(d)} title={t("d.mockTip")}>
              ◐ Mock
            </button>
            <button className="btn" onClick={() => onBreakpoint(d)} title={t("d.bpTip")}>
              ⏸ Breakpoint
            </button>
          </div>
        )}
      </div>

      {s.error && (
        <div className="error-box">
          {s.error}
          {isTunnel && (
            <div style={{ marginTop: 8 }}>
              <button className="btn" onClick={() => api.retryHost(s.host).then(() => toast(t("d.retryToast")))}>
                {t("d.retry")}
              </button>
            </div>
          )}
        </div>
      )}

      {!isTunnel && (
        <>
          <div className="tabs">
            <button className={tab === "response" ? "on" : ""} onClick={() => setTab("response")}>
              Response
            </button>
            <button className={tab === "request" ? "on" : ""} onClick={() => setTab("request")}>
              Request
            </button>
          </div>
          <div className="detail-scroll">
            {!msg ? (
              <div className="empty-body">{s.state === "pending" ? t("d.waiting") : t("d.noResponse")}</div>
            ) : (
              <>
                {params.length > 0 && <Section title={t("d.query")} rows={params} copy={copy} />}
                <Section title={t("d.headers")} rows={msg.headers} copy={copy} collapsed={tab === "response"} />
                <h4 className="sec-title">{t("d.body")}</h4>
                <BodyView body={msg.body} copy={(x) => copy(x)} />
              </>
            )}
          </div>
        </>
      )}
    </div>
  );
}

function Section({
  title,
  rows,
  copy,
  collapsed = false,
}: {
  title: string;
  rows: Header[];
  copy: (t: string) => void;
  collapsed?: boolean;
}) {
  const [open, setOpen] = useState(!collapsed);
  return (
    <>
      <h4 className="sec-title clickable" onClick={() => setOpen(!open)}>
        {open ? "▾" : "▸"} {title} <span className="count">{rows.length}</span>
      </h4>
      {open && (
        <table className="kv">
          <tbody>
            {rows.map(([k, v], i) => (
              <tr key={i} onDoubleClick={() => copy(v)}>
                <td>{k}</td>
                <td>{v}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </>
  );
}
