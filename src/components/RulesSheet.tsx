import { useState } from "react";
import { newRule, Rule } from "../api";
import { useT } from "../i18n";

type Props = {
  rules: Rule[];
  editing: Rule | null;
  onSave: (rules: Rule[]) => void;
  onClose: () => void;
};

/** Mocks + breakpoints in one simple list. */
export function RulesSheet({ rules, editing: initial, onSave, onClose }: Props) {
  const t = useT();
  const [editing, setEditing] = useState<Rule | null>(initial);

  const upsert = (r: Rule) => {
    const exists = rules.some((x) => x.id === r.id);
    onSave(exists ? rules.map((x) => (x.id === r.id ? r : x)) : [...rules, r]);
    setEditing(null);
  };

  return (
    <div className="sheet-backdrop" onMouseDown={onClose}>
      <div className="sheet" onMouseDown={(e) => e.stopPropagation()}>
        {editing ? (
          <RuleForm rule={editing} onCancel={() => setEditing(null)} onSave={upsert} />
        ) : (
          <>
            <div className="sheet-head">
              <h2>{t("r.title")}</h2>
              <span className="grow" />
              <button className="btn" onClick={() => setEditing(newRule({ kind: "mock" }))}>
                {t("r.addMock")}
              </button>
              <button className="btn" onClick={() => setEditing(newRule({ kind: "breakpoint" }))}>
                {t("r.addBp")}
              </button>
              <button className="btn ghost" onClick={onClose}>
                ✕
              </button>
            </div>
            {rules.length === 0 ? (
              <div className="hint">
                <p>
                  <b>Mock</b> — {t("r.hintMock")}
                </p>
                <p>
                  <b>Breakpoint</b> — {t("r.hintBp")}
                </p>
                <p className="muted">{t("r.hintTip")}</p>
              </div>
            ) : (
              <div className="rules">
                {rules.map((r) => (
                  <div key={r.id} className={`rule${r.enabled ? "" : " off"}`}>
                    <input
                      type="checkbox"
                      checked={r.enabled}
                      onChange={(e) => onSave(rules.map((x) => (x.id === r.id ? { ...x, enabled: e.target.checked } : x)))}
                    />
                    <span className={`pill ${r.kind === "mock" ? "pill-mock" : "pill-bp"}`}>
                      {r.kind === "mock" ? "Mock" : "Breakpoint"}
                    </span>
                    {r.method && <span className="rule-method">{r.method}</span>}
                    <span className="rule-pattern" onClick={() => setEditing(r)}>
                      {r.pattern || <em>{t("r.noUrl")}</em>}
                    </span>
                    <span className="muted small">
                      {r.kind === "mock"
                        ? `${r.status}${r.file ? " · file" : ""}`
                        : [r.onRequest && "req", r.onResponse && "res"].filter(Boolean).join(" + ")}
                    </span>
                    <button className="btn ghost" onClick={() => setEditing(r)}>
                      {t("r.edit")}
                    </button>
                    <button className="btn ghost" onClick={() => onSave(rules.filter((x) => x.id !== r.id))}>
                      {t("r.delete")}
                    </button>
                  </div>
                ))}
              </div>
            )}
          </>
        )}
      </div>
    </div>
  );
}

function RuleForm({ rule, onSave, onCancel }: { rule: Rule; onSave: (r: Rule) => void; onCancel: () => void }) {
  const t = useT();
  const [r, setR] = useState(rule);
  const set = <K extends keyof Rule>(k: K, v: Rule[K]) => setR({ ...r, [k]: v });
  const isMock = r.kind === "mock";

  return (
    <div className="form">
      <div className="sheet-head">
        <h2>{isMock ? t("r.mockTitle") : t("r.bpTitle")}</h2>
      </div>
      <label>URL</label>
      <input
        autoFocus
        value={r.pattern}
        onChange={(e) => set("pattern", e.target.value)}
        placeholder={t("r.urlPh")}
        spellCheck={false}
      />
      <div className="help">{t("r.urlHelp")}</div>

      <div className="form-row">
        <div>
          <label>{t("r.method")}</label>
          <select value={r.method} onChange={(e) => set("method", e.target.value)}>
            <option value="">{t("r.any")}</option>
            {["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "HEAD"].map((m) => (
              <option key={m}>{m}</option>
            ))}
          </select>
        </div>
        {isMock ? (
          <>
            <div>
              <label>Status</label>
              <input type="number" value={r.status} onChange={(e) => set("status", Number(e.target.value) || 200)} />
            </div>
            <div className="grow">
              <label>Content-Type</label>
              <input value={r.contentType} onChange={(e) => set("contentType", e.target.value)} />
            </div>
          </>
        ) : (
          <div className="checks">
            <label>
              <input type="checkbox" checked={r.onRequest} onChange={(e) => set("onRequest", e.target.checked)} /> {t("r.pauseReq")}
            </label>
            <label>
              <input type="checkbox" checked={r.onResponse} onChange={(e) => set("onResponse", e.target.checked)} /> {t("r.pauseRes")}
            </label>
          </div>
        )}
      </div>

      {isMock && (
        <>
          <label>Body</label>
          <textarea
            className="ed-body"
            value={r.body}
            onChange={(e) => set("body", e.target.value)}
            spellCheck={false}
            disabled={!!r.file.trim()}
            placeholder='{"ok": true}'
          />
          <label>{t("r.file")}</label>
          <input value={r.file} onChange={(e) => set("file", e.target.value)} placeholder="/Users/me/mock/users.json" />
          <label>{t("r.headers")}</label>
          <textarea
            className="ed-headers small"
            value={r.headers}
            onChange={(e) => set("headers", e.target.value)}
            placeholder="Cache-Control: no-store"
            spellCheck={false}
          />
          <div className="help">{t("r.cors")}</div>
        </>
      )}

      <div className="ed-actions">
        <button className="btn" onClick={onCancel}>
          {t("r.cancel")}
        </button>
        <button className="btn primary" disabled={!r.pattern.trim()} onClick={() => onSave(r)}>
          {t("r.save")}
        </button>
      </div>
    </div>
  );
}
