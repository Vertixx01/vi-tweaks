/** A build's output as readable rows. */
import { ArrowDown, Copy } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { copy } from "@/lib/actions";
import { fold, parse, type Level, type Row } from "@/lib/log";
import { Button, SearchBox, Segments } from ".";

const MOST = 1500;
const clock = (t: Date | null) => t?.toLocaleTimeString(undefined, { hour12: false }) ?? "";
const levelName: Partial<Record<Level, string>> = { warn: "Warning", error: "Error" };

function Entry({ row }: { row: Row }) {
  const [open, setOpen] = useState(false);
  return (
    <button className="log-row" data-level={row.level} aria-expanded={open} onClick={() => !getSelection()?.toString() && setOpen(!open)}>
      <time className="num">{clock(row.time)}</time>
      <span className="source" title={row.source}>{row.source}</span>
      <span className="words">
        {levelName[row.level] && <b>{levelName[row.level]} </b>}{row.text}
        {!open && row.fields.length > 0 && <span className="values">{row.fields.map(([k, v]) => `${k} ${v}`).join(", ")}</span>}
        {open && row.fields.length > 0 && <dl className="facts">{row.fields.map(([k, v], i) => <div key={i} style={{ display: "contents" }}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>}
        {open && row.times > 1 && <span className="values">Printed {row.times} times{row.first && `, first at ${clock(row.first)}`}. This is the newest.</span>}
      </span>
      <span className="times num">{row.times > 1 && `${row.times}×`}</span>
    </button>
  );
}

type Show = "short" | "problems" | "all";

export function OutputLog({ text }: { text: string }) {
  const [show, setShow] = useState<Show>("short");
  const [find, setFind] = useState("");
  const [following, setFollowing] = useState(true);
  const box = useRef<HTMLDivElement>(null);
  const lines = useMemo(() => parse(text), [text]);
  const problems = useMemo(() => lines.filter((l) => l.level === "warn" || l.level === "error"), [lines]);
  const rows = useMemo(() => {
    const words = find.toLowerCase().split(/\s+/).filter(Boolean);
    const from = (show === "problems" ? problems : lines).filter((l) => words.every((w) => l.raw.toLowerCase().includes(w)));
    return show === "all" ? from.map((l): Row => ({ ...l, times: 1, first: l.time })) : fold(from);
  }, [lines, problems, show, find]);
  const shown = rows.slice(-MOST);
  const toEnd = () => { if (box.current) box.current.scrollTop = box.current.scrollHeight; };
  useEffect(() => { if (following) toEnd(); }, [shown, following]);
  return (
    <div className="log">
      <div className="log-tools">
        <Segments label="Show" value={show} change={setShow} choices={[{ value: "short", label: "Short" }, { value: "problems", label: `Warnings ${problems.length || ""}`.trim() }, { value: "all", label: "Every line" }]} />
        <div className="grow" style={{ maxWidth: 260 }}><SearchBox label="Search the output" value={find} change={setFind} /></div>
        <div className="grow" />
        {!following && <Button small icon={ArrowDown} onClick={() => setFollowing(true)}>Newest</Button>}
        <Button small icon={Copy} onClick={() => void copy(lines.map((l) => l.raw).join("\n"), "Output copied")}>Copy all</Button>
      </div>
      <div className="log-lines selectable" ref={box} role="log" aria-label="Build output" tabIndex={0}
        onScroll={(e) => { const b = e.currentTarget; setFollowing(b.scrollHeight - b.scrollTop - b.clientHeight < 40); }}>
        {rows.length > MOST && <p className="dim small" style={{ padding: "8px 12px" }}>Showing the newest {MOST.toLocaleString()} of {rows.length.toLocaleString()} lines. Copy all has the rest.</p>}
        {shown.map((r) => <Entry key={show === "all" ? r.at : `${r.source}${r.text.replace(/\d/g, "").slice(0, 40)}${r.first?.getTime() ?? r.at}`} row={r} />)}
        {!rows.length && <p className="muted" style={{ padding: 14 }}>{find ? "No line matches." : show === "problems" ? "No warnings or errors were printed." : "Nothing was printed."}</p>}
      </div>
    </div>
  );
}
