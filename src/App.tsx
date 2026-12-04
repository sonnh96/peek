import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, FlowDetail as Detail, FlowSummary, Info, newRule, Rule } from "./api";
import { flows, startFlowSync, useFlowsVersion } from "./store";
import { stripScheme, urlWithoutQuery } from "./util";
import { getLang, Lang, setLang, t as tr, useT } from "./i18n";
import { FlowList } from "./components/FlowList";
import { FlowDetail } from "./components/FlowDetail";
import { RulesSheet } from "./components/RulesSheet";
import { SettingsSheet } from "./components/SettingsSheet";

type Chip = "all" | "api" | "errors" | "paused";

export default function App() {
  const t = useT();
  const version = useFlowsVersion();
  const [info, setInfo] = useState<Info | null>(null);
  const [query, setQuery] = useState("");
  const [chip, setChip] = useState<Chip>("all");
  const [selected, setSelected] = useState<number | null>(null);
  const [sheet, setSheet] = useState<null | "rules" | "settings">(null);
  const [editingRule, setEditingRule] = useState<Rule | null>(null);
  const [toastMsg, setToastMsg] = useState<string | null>(null);
  const [split, setSplit] = useState(() => Number(localStorage.getItem("peek.split")) || 0.5);
  const [busyProxy, setBusyProxy] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);
  const toastTimer = useRef<number>(undefined);

  const toast = useCallback((m: string) => {
    setToastMsg(m);
    clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToastMsg(null), 2400);
  }, []);

  const refresh = useCallback(
    () =>
      api
        .info()
        .then((i) => {
          // Saved language wins; otherwise keep the OS-detected one and tell the backend.
          if (i.lang === "en" || i.lang === "vi") setLang(i.lang);
          else api.setLang(getLang());
          setInfo(i);
        })
        .catch(() => {}),
    [],
  );

  const changeLang = (l: Lang) => {
    setLang(l);
    api.setLang(l).then(refresh);
  };

  useEffect(() => {
    startFlowSync();
    refresh();
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, [refresh]);

  // ---- filtering
  const all = useMemo(() => flows.all(), [version]);
  const pausedCount = useMemo(() => all.filter((f) => f.state === "paused").length, [all]);
  const visible = useMemo(() => {
    const q = query.trim().toLowerCase();
    return all.filter((f) => {
      if (chip === "api" && !(f.contentType && /json|xml|graphql|protobuf/.test(f.contentType))) return false;
      if (chip === "errors" && !(f.state === "error" || (f.status ?? 0) >= 400)) return false;
      if (chip === "paused" && f.state !== "paused") return false;
      if (!q) return true;
      return f.url.toLowerCase().includes(q) || f.method.toLowerCase() === q || String(f.status) === q;
    });
  }, [all, query, chip]);

  useEffect(() => {
    if (chip === "paused" && pausedCount === 0) setChip("all");
  }, [pausedCount, chip]);

  // Jump to the first paused flow when a breakpoint hits.
  const prevPaused = useRef(0);
  useEffect(() => {
    if (pausedCount > prevPaused.current) {
      const p = all.find((f) => f.state === "paused");
      if (p) setSelected(p.id);
    }
    prevPaused.current = pausedCount;
  }, [pausedCount, all]);

  const selectedFlow: FlowSummary | undefined = selected != null ? flows.map.get(selected) : undefined;

  // ---- actions
  const toggleRecording = async () => {
    if (!info) return;
    await api.setRecording(!info.recording);
    refresh();
  };

  const toggleSystemProxy = async () => {
    if (!info) return;
    setBusyProxy(true);
    try {
      await api.setSystemProxy(!info.systemProxy);
      toast(info.systemProxy ? tr("sys.toastOff") : tr("sys.toastOn"));
    } catch (e) {
      toast(String(e));
    } finally {
      setBusyProxy(false);
      refresh();
    }
  };

  const clear = () => {
    api.clear();
    setSelected(null);
  };

  const saveRules = async (rules: Rule[]) => {
    await api.saveRules(rules);
    refresh();
  };

  const patternFor = (d: Detail) => stripScheme(urlWithoutQuery(d.summary.url));

  const mockFrom = (d: Detail) => {
    const res = d.response;
    setEditingRule(
      newRule({
        kind: "mock",
        pattern: patternFor(d),
        method: d.summary.method,
        status: d.summary.status ?? 200,
        contentType: d.summary.contentType ?? "application/json",
        body: res?.body.kind === "text" ? (res.body.text ?? "") : "",
      }),
    );
    setSheet("rules");
  };

  const breakpointFrom = async (d: Detail) => {
    if (!info) return;
    await saveRules([...info.rules, newRule({ kind: "breakpoint", pattern: patternFor(d), method: d.summary.method })]);
    toast(tr("toast.bpAdded"));
  };

  // ---- keyboard
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = (e.target as HTMLElement).closest("input, textarea, select");
      if (e.metaKey && e.key === "k") {
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
      } else if (e.metaKey && e.key === "Backspace" && !typing) {
        e.preventDefault();
        clear();
      } else if (e.metaKey && e.key === "r" && selected != null) {
        e.preventDefault();
        api.repeat(selected).then(setSelected).catch((x) => toast(String(x)));
      } else if (e.key === "Escape") {
        if (sheet) setSheet(null);
        else if (typing) (e.target as HTMLElement).blur();
        else setSelected(null);
      } else if (!typing && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
        e.preventDefault();
        if (!visible.length) return;
        const i = visible.findIndex((f) => f.id === selected);
        const next = e.key === "ArrowDown" ? Math.min(visible.length - 1, i + 1) : Math.max(0, i < 0 ? visible.length - 1 : i - 1);
        setSelected(visible[next].id);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  // ---- split pane
  const startDrag = (e: React.MouseEvent) => {
    e.preventDefault();
    const move = (ev: MouseEvent) => {
      const v = Math.min(0.8, Math.max(0.25, ev.clientX / window.innerWidth));
      setSplit(v);
      localStorage.setItem("peek.split", String(v));
    };
    const up = () => {
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };

  const recording = info?.recording ?? true;
  const activeRules = info?.rules.filter((r) => r.enabled).length ?? 0;

  return (
    <div className="app">
      {/* ---------- toolbar (doubles as the window title bar) */}
      <header className="toolbar" data-tauri-drag-region>
        <button
          className={`rec${recording ? " on" : ""}`}
          onClick={toggleRecording}
          title={recording ? t("rec.tipOn") : t("rec.tipOff")}
        >
          <span className="rec-dot" />
          {recording ? t("rec.on") : t("rec.off")}
        </button>

        <button
          className={`switch${info?.systemProxy ? " on" : ""}`}
          disabled={busyProxy}
          onClick={toggleSystemProxy}
          title={t("sys.tip")}
        >
          <span className="knob" />
          {t("sys.label")}
        </button>

        <div className="search">
          <input
            ref={searchRef}
            placeholder={t("search.ph")}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            spellCheck={false}
          />
          {query && (
            <button className="clear-q" onClick={() => setQuery("")}>
              ✕
            </button>
          )}
        </div>

        <div className="chips">
          {(
            [
              ["all", t("chip.all")],
              ["api", t("chip.api")],
              ["errors", t("chip.errors")],
              ...(pausedCount ? [["paused", t("chip.paused", { n: pausedCount })]] : []),
            ] as [Chip, string][]
          ).map(([k, label]) => (
            <button key={k} className={`chip${chip === k ? " on" : ""}${k === "paused" ? " chip-paused" : ""}`} onClick={() => setChip(k)}>
              {label}
            </button>
          ))}
        </div>

        <span className="grow" data-tauri-drag-region />

        <button className="btn ghost" onClick={clear} title={t("btn.clearTip")}>
          {t("btn.clear")}
        </button>
        <button
          className="btn ghost"
          onClick={() => {
            setEditingRule(null);
            setSheet("rules");
          }}
        >
          {t("btn.rules")}{activeRules > 0 && <span className="count-badge">{activeRules}</span>}
        </button>
        <button className="btn ghost icon" onClick={() => setSheet("settings")} title={t("btn.settings")}>
          ⚙
        </button>
      </header>

      {info && !info.caTrusted && info.sslEnabled && (
        <div className="banner">
          <span>{t("banner.ca")}</span>
          <button
            className="btn primary"
            onClick={async () => {
              try {
                const ok = await api.installCa();
                toast(ok ? tr("toast.caOk") : tr("toast.caMaybe"));
              } catch (e) {
                toast(String(e));
              }
              refresh();
            }}
          >
            {t("btn.installCa")}
          </button>
        </div>
      )}

      {/* ---------- main */}
      <main className="main">
        <section className="pane-list" style={{ width: selectedFlow ? `${split * 100}%` : "100%" }}>
          {all.length === 0 ? (
            <Empty info={info} onEnable={toggleSystemProxy} busy={busyProxy} />
          ) : visible.length === 0 ? (
            <div className="empty">{t("list.noMatch")}</div>
          ) : (
            <FlowList items={visible} selected={selected} onSelect={setSelected} />
          )}
        </section>
        {selectedFlow && (
          <>
            <div className="splitter" onMouseDown={startDrag} />
            <section className="pane-detail">
              <FlowDetail
                key={selectedFlow.id}
                summary={selectedFlow}
                toast={toast}
                onSelect={setSelected}
                onMock={mockFrom}
                onBreakpoint={breakpointFrom}
                onFilter={(q) => setQuery(q)}
              />
            </section>
          </>
        )}
      </main>

      {/* ---------- status bar */}
      <footer className="statusbar">
        <span>
          Proxy <code>127.0.0.1:{info?.port ?? "…"}</code>
          {info?.localIp && (
            <>
              {" "}
              · LAN <code>{info.localIp}:{info.port}</code>
            </>
          )}
        </span>
        <span className="grow" />
        <span>
          {visible.length === all.length
            ? t("status.count", { n: all.length })
            : t("status.countOf", { a: visible.length, b: all.length })}
        </span>
        <span className="lang-switch">
          {(["en", "vi"] as Lang[]).map((l) => (
            <button key={l} className={getLang() === l ? "on" : ""} onClick={() => changeLang(l)}>
              {l.toUpperCase()}
            </button>
          ))}
        </span>
      </footer>

      {sheet === "rules" && info && (
        <RulesSheet rules={info.rules} editing={editingRule} onSave={saveRules} onClose={() => setSheet(null)} />
      )}
      {sheet === "settings" && info && (
        <SettingsSheet info={info} refresh={refresh} toast={toast} onClose={() => setSheet(null)} lang={getLang()} onLang={changeLang} />
      )}
      {toastMsg && <div className="toast">{toastMsg}</div>}
    </div>
  );
}

function Empty({ info, onEnable, busy }: { info: Info | null; onEnable: () => void; busy: boolean }) {
  const t = useT();
  if (!info) return null;
  return (
    <div className="empty onboarding">
      <div className="logo">◉</div>
      <h1>{t("empty.title")}</h1>
      {!info.systemProxy ? (
        <>
          <p>{t("empty.enable")}</p>
          <button className="btn primary big" disabled={busy} onClick={onEnable}>
            {t("sys.label")}
          </button>
        </>
      ) : (
        <p>{t("empty.listening")}</p>
      )}
      <div className="alt">
        <div>
          <b>{t("empty.phone")}</b>{" "}
          {t("empty.phoneText", { addr: `${info.localIp ?? "IP"}:${info.port}`, url: "http://peek.ssl" })}
        </div>
        <div>
          <b>{t("empty.terminal")}</b> <code>export https_proxy=http://127.0.0.1:{info.port} http_proxy=http://127.0.0.1:{info.port}</code>
        </div>
      </div>
    </div>
  );
}
