import { useMemo, useState } from "react";
import { BodyView as Body } from "../api";
import { fmtSize, highlightJson, tryPrettyJson } from "../util";
import { useT } from "../i18n";

const HIGHLIGHT_LIMIT = 600_000;

export function BodyView({ body, copy }: { body: Body; copy: (text: string) => void }) {
  const t = useT();
  const [raw, setRaw] = useState(false);
  const pretty = useMemo(() => (body.kind === "text" && body.text ? tryPrettyJson(body.text) : null), [body]);

  if (body.kind === "empty") return <div className="empty-body">{t("b.empty")}</div>;

  const meta = (
    <div className="body-meta">
      <span>
        {body.decodedSize !== body.size
          ? t("b.decoded", { a: fmtSize(body.size), b: fmtSize(body.decodedSize) })
          : fmtSize(body.size)}
      </span>
      {body.note && <span className="note">{body.note}</span>}
      <span className="grow" />
      {pretty && (
        <button className="link" onClick={() => setRaw(!raw)}>
          {raw ? t("b.pretty") : t("b.raw")}
        </button>
      )}
      {body.text && (
        <button className="link" onClick={() => copy(body.text!)}>
          {t("b.copy")}
        </button>
      )}
    </div>
  );

  if (body.kind === "image")
    return (
      <>
        {meta}
        <div className="img-wrap">
          <img src={body.dataUrl!} />
        </div>
      </>
    );

  const text = !raw && pretty ? pretty : (body.text ?? "");
  return (
    <>
      {meta}
      {!raw && pretty && pretty.length < HIGHLIGHT_LIMIT ? (
        <pre className="code" dangerouslySetInnerHTML={{ __html: highlightJson(pretty) }} />
      ) : (
        <pre className="code">{text}</pre>
      )}
    </>
  );
}
