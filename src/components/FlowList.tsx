import { memo, useEffect, useLayoutEffect, useRef, useState } from "react";
import { FlowSummary } from "../api";
import { fmtMs, fmtSize, tone, typeLabel } from "../util";
import { useT } from "../i18n";

const ROW = 30;
const OVERSCAN = 12;

type Props = {
  items: FlowSummary[];
  selected: number | null;
  onSelect: (id: number) => void;
};

/** Virtualized list: only the visible rows are rendered, so 20k flows stay smooth. */
export function FlowList({ items, selected, onSelect }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const [scroll, setScroll] = useState(0);
  const [height, setHeight] = useState(600);
  const follow = useRef(true);

  useLayoutEffect(() => {
    const el = ref.current!;
    const ro = new ResizeObserver(() => setHeight(el.clientHeight));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // Stick to the bottom while new traffic arrives, unless the user scrolled up.
  useEffect(() => {
    const el = ref.current!;
    if (follow.current) el.scrollTop = el.scrollHeight;
  }, [items.length]);

  // Keep the selected row visible when navigating with the keyboard.
  useEffect(() => {
    if (selected == null) return;
    const idx = items.findIndex((f) => f.id === selected);
    const el = ref.current;
    if (idx < 0 || !el) return;
    const top = idx * ROW;
    if (top < el.scrollTop) el.scrollTop = top;
    else if (top + ROW > el.scrollTop + el.clientHeight) el.scrollTop = top + ROW - el.clientHeight;
  }, [selected]); // eslint-disable-line react-hooks/exhaustive-deps

  const onScroll = () => {
    const el = ref.current!;
    setScroll(el.scrollTop);
    follow.current = el.scrollTop + el.clientHeight >= el.scrollHeight - ROW;
  };

  const start = Math.max(0, Math.floor(scroll / ROW) - OVERSCAN);
  const end = Math.min(items.length, Math.ceil((scroll + height) / ROW) + OVERSCAN);

  return (
    <div className="list" ref={ref} onScroll={onScroll}>
      <div style={{ height: items.length * ROW, position: "relative" }}>
        {items.slice(start, end).map((f, i) => (
          <Row key={f.id} f={f} top={(start + i) * ROW} active={f.id === selected} onSelect={onSelect} />
        ))}
      </div>
    </div>
  );
}

const Row = memo(function Row({
  f,
  top,
  active,
  onSelect,
}: {
  f: FlowSummary;
  top: number;
  active: boolean;
  onSelect: (id: number) => void;
}) {
  const tr = useT();
  const t = tone(f);
  const status =
    f.state === "paused" ? "⏸" : f.state === "error" ? "ERR" : f.kind === "tunnel" ? "🔒" : (f.status ?? "…");
  return (
    <div
      className={`row tone-${t}${active ? " active" : ""}`}
      style={{ transform: `translateY(${top}px)`, height: ROW }}
      onMouseDown={() => onSelect(f.id)}
      title={f.error ?? f.url}
    >
      <span className="c-dot" />
      <span className="c-method">{f.kind === "tunnel" ? "HTTPS" : f.method}</span>
      <span className="c-status">{status}</span>
      <span className="c-host">{f.host}</span>
      <span className="c-path">
        {f.kind === "tunnel" ? <em>{f.error ? tr("list.tunnelErr") : tr("list.tunnel")}</em> : f.path}
        {f.mocked && <span className="pill pill-mock">mock</span>}
        {f.kind === "ws" && <span className="pill">ws</span>}
      </span>
      <span className="c-type">{typeLabel(f.contentType)}</span>
      <span className="c-size">{fmtSize(f.resSize)}</span>
      <span className="c-time">{fmtMs(f.durationMs)}</span>
    </div>
  );
});
