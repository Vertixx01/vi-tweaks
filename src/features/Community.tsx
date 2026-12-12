import { ArrowDown, ExternalLink, RefreshCw } from "lucide-react";
import { useMemo, useState } from "react";
import { openUrl } from "@/lib/api";
import { ago, fixed, percent, sentence } from "@/lib/format";
import { loadCommunity, useApp } from "@/lib/store";
import type { Community as Data, CommunityBuild } from "@/lib/types";
import { Button, Empty, Head, Loading, Note, SearchBox, Segments, Switch, Tag, Tip } from "@/ui";
import { Bar } from "@/ui/charts";
import { Dialog } from "@/ui/layers";

type Rt = "main" | "off" | "on";
type Key = "score" | "fps" | "vram" | "render" | "works" | "reports";
/** One row under the chosen conditions. Figures from different ray tracing modes never share a column. */
interface Row { b: CommunityBuild; score: number | null; fps: number | null; render: number | null; vram: number | null; works: number | null; reports: number; rt: string | null }

export function rowFor(b: CommunityBuild, rt: Rt): Row | null {
  if (rt === "main" || rt === b.rt) {
    return { b, score: b.score, fps: b.fps, render: b.render, vram: b.vram_gb, works: b.works_share, reports: b.reports, rt: b.rt };
  }
  const m = b.modes[rt];
  return m ? { b, score: m.score, fps: m.fps, render: m.render, vram: null, works: null, reports: b.reports, rt } : null;
}
const rtText = (rt: string | null) => (rt === "on" ? "on" : rt === "off" ? "off" : "not stated");

/** What stops two sets of reports from being a fair comparison. */
export function unlike(rows: Row[]): string[] {
  const out: string[] = [];
  if (new Set(rows.map((r) => r.rt ?? "?")).size > 1) out.push("Some figures were measured with ray tracing on and others with it off. Pick one mode above the table to compare like with like.");
  const makers = rows.map((r) => Object.entries(r.b.by_vendor).filter(([, v]) => v.reports).sort((a, b) => b[1].reports - a[1].reports)[0]?.[0]);
  if (new Set(makers).size > 1) out.push(`Most reports come from different card makers: ${rows.map((r, i) => `${r.b.name} ${makers[i] ?? "unknown"}`).join(", ")}.`);
  const few = rows.filter((r) => r.reports < 5);
  if (few.length) out.push(`Very few reports for ${few.map((r) => `${r.b.name} (${r.reports})`).join(", ")}, so one PC can sway the result.`);
  return out;
}

const columns: { key: Key; name: string; tip: string; show: (r: Row) => string }[] = [
  { key: "score", name: "Score", tip: "PortWatch's own score out of 100, from speed, picture and memory use.", show: (r) => fixed(r.score, 1) },
  { key: "fps", name: "FPS", tip: "Typical frame rate across reports. It depends on the testers' PCs, not yours.", show: (r) => fixed(r.fps, 1) },
  { key: "vram", name: "VRAM", tip: "Graphics memory used. “or more” means the testers' cards were full.", show: (r) => (r.vram === null ? "–" : `${r.vram.toFixed(1)} GB${r.b.vram_is_minimum ? " or more" : ""}`) },
  { key: "render", name: "Looks right", tip: "How much of the picture testers say is drawn correctly.", show: (r) => percent(r.render) },
  { key: "works", name: "Works", tip: "Share of reports saying the game was playable or ran at all.", show: (r) => percent(r.works) },
  { key: "reports", name: "Reports", tip: "More reports make the figures more reliable.", show: (r) => String(r.reports) },
];

function Details({ row, mine }: { row: Row; mine?: string }) {
  const { b } = row;
  const features = Object.entries(b.features).sort((x, y) => x[1] - y[1]);
  const split = (name: string, map: CommunityBuild["by_os"]) => {
    const list = Object.entries(map).filter(([, v]) => v.reports);
    return list.length > 0 && (
      <section className="section"><h2>{name}</h2><dl className="facts">{list.map(([k, v]) => <div key={k} style={{ display: "contents" }}><dt>{k}</dt><dd className="num">{v.fps ? `${fixed(v.fps, 1)} fps` : "no frame rate"} from {v.reports === 1 ? "1 report" : `${v.reports} reports`}</dd></div>)}</dl></section>
    );
  };
  return (
    <aside className="inspector" aria-label={`Details for ${b.name}`}>
      <div className="stack">
        <div><h2 className="plain" style={{ fontSize: 15 }}>{b.name}</h2><p className="muted">{[sentence(b.status), b.reached && `reaches ${b.reached}`].filter(Boolean).join(", ")}</p></div>
        {mine && <Tag tone="good">This is your build “{mine}”</Tag>}
        {b.burst && <Note tone="warn">Many reports arrived at once, so PortWatch treats these figures with care.</Note>}
        {b.status !== "testing" && <Note tone="warn">PortWatch marks this build as {b.status}. Its figures may be old.</Note>}
        <dl className="facts">
          <dt>Ray tracing</dt><dd>{rtText(row.rt)}</dd>
          <dt>Frame rate</dt><dd className="num">{fixed(row.fps, 1)}{b.fps_range && row.rt === b.rt && ` (usually ${fixed(b.fps_range[0], 0)} to ${fixed(b.fps_range[1], 0)})`}</dd>
          <dt>System memory</dt><dd className="num">{b.ram_gb ? `${fixed(b.ram_gb, 1)} GB${b.ram_is_minimum ? " or more" : ""}` : "–"}</dd>
          <dt>Crashes</dt><dd className="num">{b.crashes_per_hour === null ? "–" : `${b.crashes_per_hour.toFixed(2)} an hour`}</dd>
          <dt>Testers</dt><dd className="num">{b.testers}, of whom {b.with_evidence} sent proof</dd>
        </dl>
        {b.repo && <div><Button small icon={ExternalLink} onClick={() => void openUrl(`https://github.com/${b.repo}`)}>Project page</Button></div>}
      </div>
      {Object.keys(b.modes).length > 1 && (
        <section className="section" style={{ marginTop: 16 }}><h2>With and without ray tracing</h2>
          <table className="table"><thead><tr><th>Ray tracing</th><th className="r">Score</th><th className="r">FPS</th><th className="r">Looks right</th></tr></thead>
            <tbody>{Object.entries(b.modes).map(([k, m]) => <tr key={k}><td>{sentence(k)}</td><td className="r">{fixed(m.score, 1)}</td><td className="r">{fixed(m.fps, 1)}</td><td className="r">{percent(m.render)}</td></tr>)}</tbody></table>
        </section>
      )}
      {features.length > 0 && (
        <section className="section"><h2>What is drawn correctly</h2>
          <div className="stack" style={{ gap: 7, marginTop: 8 }}>{features.map(([k, v]) => <div key={k} style={{ display: "grid", gridTemplateColumns: "96px 1fr 36px", gap: 10, alignItems: "center" }}><span className="muted">{sentence(k === "raytracing" ? "ray tracing" : k === "hud" ? "HUD" : k)}</span><Bar share={v} /><span className="num small" style={{ textAlign: "right" }}>{percent(v)}</span></div>)}</div>
        </section>
      )}
      {split("By card maker", b.by_vendor)}
      {split("By system", b.by_os)}
    </aside>
  );
}

function Compare({ rows, close }: { rows: Row[]; close: () => void }) {
  const warnings = unlike(rows);
  return (
    <Dialog wide title="Compare builds" open close={close} foot={<Button onClick={close}>Close</Button>}>
      <div className="stack">
        {warnings.length > 0 && <Note tone="warn"><b>Not a fair comparison.</b>{warnings.map((w) => <p key={w}>{w}</p>)}</Note>}
        <table className="table">
          <thead><tr><th />{rows.map((r) => <th key={r.b.id} className="r">{r.b.name}</th>)}</tr></thead>
          <tbody>
            <tr><td className="muted">Ray tracing</td>{rows.map((r) => <td key={r.b.id} className="r">{rtText(r.rt)}</td>)}</tr>
            {columns.map((c) => <tr key={c.key}><td className="muted">{c.name}</td>{rows.map((r) => <td key={r.b.id} className="r">{c.show(r)}</td>)}</tr>)}
            <tr><td className="muted">Crashes an hour</td>{rows.map((r) => <td key={r.b.id} className="r">{fixed(r.b.crashes_per_hour, 2)}</td>)}</tr>
          </tbody>
        </table>
        <p className="small dim">Testers used their own PCs, so differences of a few frames a second mean little.</p>
      </div>
    </Dialog>
  );
}

/** Shown on every page that uses PortWatch data, so its age is never hidden. */
export function DataAge({ data }: { data: Data | null }) {
  const busy = useApp((s) => s.communityBusy);
  const online = useApp((s) => s.config.online);
  const s = data?.builds ?? data?.mods;
  return (
    <>
      {s && <span className="dim small">Updated {ago(s.updated_at)}, checked {ago(s.checked_at)}</span>}
      <Button icon={RefreshCw} busy={busy} blocked={!online && "Going online is turned off in Settings"} onClick={() => void loadCommunity(true)}>Refresh</Button>
    </>
  );
}

export function Community() {
  const data = useApp((s) => s.community);
  const busy = useApp((s) => s.communityBusy);
  const builds = useApp((s) => s.report.builds);
  const maker = useApp((s) => s.hardware?.gpus[s.hardware.primary_gpu_index]?.vendor);
  const [find, setFind] = useState("");
  const [rt, setRt] = useState<Rt>("main");
  const [mine, setMine] = useState(false);
  const [old, setOld] = useState(false);
  const [sort, setSort] = useState<Key>("score");
  const [open, setOpen] = useState<string | null>(null);
  const [picked, setPicked] = useState<string[]>([]);
  const [comparing, setComparing] = useState(false);
  const rows = useMemo(() => {
    const q = find.toLowerCase();
    return (data?.builds?.data ?? [])
      .filter((b) => (old || b.status === "testing") && `${b.name} ${b.repo ?? ""}`.toLowerCase().includes(q))
      .filter((b) => !mine || !maker || Object.entries(b.by_vendor).some(([k, v]) => k.toLowerCase() === maker.toLowerCase() && v.reports > 0))
      .flatMap((b) => rowFor(b, rt) ?? [])
      .sort((a, b) => (b[sort] ?? -1) - (a[sort] ?? -1) || b.reports - a.reports);
  }, [data, find, rt, mine, old, sort, maker]);
  const shown = rows.find((r) => r.b.id === open) ?? rows[0];
  const chosen = picked.flatMap((id) => rows.find((r) => r.b.id === id) ?? []);
  const yours = (id: string) => builds.find((b) => b.portwatch_id === id)?.name;
  if (!data?.builds) {
    return <><Head title="Community" actions={<DataAge data={data} />} />{busy || !data ? <Loading>Reading community reports</Loading> : <Empty title="No community data yet">{data.problems.join(" ") || "Refresh to fetch it from PortWatch."}</Empty>}</>;
  }
  return (
    <>
      <Head title="Community" actions={<DataAge data={data} />}>Test results PortWatch collected from {data.testers.toLocaleString()} players. They show what others saw on their own PCs, not what you will get.</Head>
      {data.problems.length > 0 && <div style={{ padding: "0 24px 12px" }}><Note tone="warn"><b>The last refresh had problems, so some of this is older.</b> {data.problems.join(" ")}</Note></div>}
      <div className="row wrap" style={{ padding: "0 24px 12px", gap: 14 }}>
        <div style={{ width: 220 }}><SearchBox label="Search builds" value={find} change={setFind} /></div>
        <Segments label="Ray tracing" value={rt} change={setRt} choices={[{ value: "main", label: "Most reported" }, { value: "off", label: "Ray tracing off" }, { value: "on", label: "Ray tracing on" }]} />
        {maker && maker !== "Other" && <label className="row muted"><Switch label={`Tested on ${maker}`} on={mine} change={setMine} />Tested on {maker}</label>}
        <label className="row muted"><Switch label="Include retired builds" on={old} change={setOld} />Include retired</label>
        <div className="grow" />
        <Button blocked={chosen.length < 2 && "Tick two to four builds in the table"} onClick={() => setComparing(true)}>Compare{chosen.length > 0 && ` ${chosen.length}`}</Button>
      </div>
      <div className="page-body flush">
        <div className="split-main">
          <table className="table builds">
            <thead><tr><th style={{ width: 36, paddingRight: 0 }}><span className="dim" /></th><th>Build</th>{columns.map((c) => (
              <th key={c.key} className="r" aria-sort={sort === c.key ? "descending" : undefined}><Tip text={c.tip}><button onClick={() => setSort(c.key)} style={sort === c.key ? { color: "var(--text)" } : undefined}>{c.name}{sort === c.key && <ArrowDown aria-hidden />}</button></Tip></th>
            ))}</tr></thead>
            <tbody>{rows.map((r) => (
              <tr key={r.b.id} aria-selected={r === shown} onClick={() => setOpen(r.b.id)}>
                <td onClick={(e) => e.stopPropagation()}><input type="checkbox" className="check" aria-label={`Compare ${r.b.name}`} checked={picked.includes(r.b.id)} disabled={!picked.includes(r.b.id) && picked.length >= 4}
                  style={{ accentColor: "var(--accent)" }} onChange={(e) => setPicked((p) => (e.target.checked ? [...p, r.b.id] : p.filter((x) => x !== r.b.id)))} /></td>
                <td><button onClick={() => setOpen(r.b.id)}><b>{r.b.name}</b></button>{" "}{yours(r.b.id) && <Tag tone="good" tip={yours(r.b.id)}>Installed</Tag>}{r.b.status !== "testing" && <span className="dim small"> {r.b.status}</span>}<div className="dim small">Ray tracing {rtText(r.rt)}</div></td>
                {columns.map((c) => <td key={c.key} className="r">{c.show(r)}</td>)}
              </tr>
            ))}</tbody>
          </table>
          {!rows.length && <Empty title="No build matches">Try a shorter search or fewer filters.</Empty>}
        </div>
        {shown && <Details row={shown} mine={yours(shown.b.id)} />}
      </div>
      {comparing && chosen.length > 1 && <Compare rows={chosen} close={() => setComparing(false)} />}
    </>
  );
}
