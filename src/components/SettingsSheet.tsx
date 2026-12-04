import { useState } from "react";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { api, Info } from "../api";
import { Lang, useT } from "../i18n";

type Props = { info: Info; refresh: () => void; toast: (m: string) => void; onClose: () => void; lang: Lang; onLang: (l: Lang) => void };

export function SettingsSheet({ info, refresh, toast, onClose, lang, onLang }: Props) {
  const t = useT();
  const [port, setPort] = useState(String(info.port));
  const [bypass, setBypass] = useState(info.bypass.join("\n"));
  const [busy, setBusy] = useState(false);

  const run = async (fn: () => Promise<unknown>, ok?: string) => {
    setBusy(true);
    try {
      await fn();
      if (ok) toast(ok);
    } catch (e) {
      toast(String(e));
    } finally {
      setBusy(false);
      refresh();
    }
  };

  const proxyAddr = `${info.localIp ?? "IP"}:${info.port}`;

  return (
    <div className="sheet-backdrop" onMouseDown={onClose}>
      <div className="sheet" onMouseDown={(e) => e.stopPropagation()}>
        <div className="sheet-head">
          <h2>{t("s.title")}</h2>
          <span className="grow" />
          <button className="btn ghost" onClick={onClose}>
            ✕
          </button>
        </div>

        <section className="set">
          <div className="set-row">
            <h3 className="grow">{t("s.lang")}</h3>
            <div className="chips">
              {(["en", "vi"] as Lang[]).map((l) => (
                <button key={l} className={`chip${lang === l ? " on" : ""}`} onClick={() => onLang(l)}>
                  {l === "en" ? "English" : "Tiếng Việt"}
                </button>
              ))}
            </div>
          </div>
        </section>

        <section className="set">
          <h3>{t("s.cert")}</h3>
          <p className="muted">
            {t("s.certText")}
          </p>
          <div className="set-row">
            <span className={info.caTrusted ? "ok-text" : "warn-text"}>
              {info.caTrusted ? t("s.trusted") : t("s.notTrusted")}
            </span>
            <span className="grow" />
            <button className="btn" onClick={() => revealItemInDir(info.caPath)}>
              {t("s.openFile")}
            </button>
            {!info.caTrusted && (
              <button className="btn primary" disabled={busy} onClick={() => run(api.installCa, t("toast.caOk"))}>
                {t("btn.installCa")}
              </button>
            )}
          </div>
          <label className="toggle">
            <input
              type="checkbox"
              checked={info.sslEnabled}
              onChange={(e) => run(() => api.setSsl(e.target.checked))}
            />
            {t("s.decrypt")}
          </label>
          <label>{t("s.bypass")}</label>
          <textarea className="ed-headers small" value={bypass} onChange={(e) => setBypass(e.target.value)} spellCheck={false} />
          <div className="set-row">
            <span className="grow" />
            <button className="btn" onClick={() => run(() => api.setBypass(bypass.split("\n")), t("s.saved"))}>
              {t("s.saveList")}
            </button>
          </div>
        </section>

        <section className="set">
          <h3>{t("s.devices")}</h3>
          <ol className="steps">
            <li>
              {t("s.step1")} <code>{proxyAddr}</code>
            </li>
            <li>
              {t("s.step2", { url: "http://peek.ssl" })}
            </li>
          </ol>
        </section>

        <section className="set">
          <h3>{t("s.port")}</h3>
          <div className="set-row">
            <input className="port" value={port} onChange={(e) => setPort(e.target.value.replace(/\D/g, ""))} />
            <button
              className="btn"
              disabled={busy || Number(port) === info.port}
              onClick={() => run(() => api.setPort(Number(port)), t("s.portToast", { port }))}
            >
              {t("s.apply")}
            </button>
          </div>
        </section>
      </div>
    </div>
  );
}
