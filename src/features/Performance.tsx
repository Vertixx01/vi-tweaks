import { Circle, Copy, FileDown, Pencil, Square, Trash2 } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { copy, stopRecording } from "@/lib/actions";
import { call } from "@/lib/api";
import { ago, duration, fixed, gb } from "@/lib/format";
import { attempt, confirm, get, toast, useApp } from "@/lib/store";
import type { Recording, RecordingInfo, SensorSample, Summary } from "@/lib/types";
import { Button, Empty, Head, IconButton, Loading, Note, RightClick, Segments, Tag, Tip } from "@/ui";
import { Legend, LineChart, steadyTop, valueAt, type Series } from "@/ui/charts";
import { Dialog } from "@/ui/layers";

const sourceText = { build: "Frame times reported by the build itself", hook: "Frame times from the VI Tweaks library", presentmon: "Frame times from Windows, read with PresentMon" };
interface Metric { label: string; tip: string; read: (s: Summary) => number | null; digits: number; unit: string; better: "more" | "less" }
const METRICS: Metric[] = [
  { label: "Average", tip: "Frames shown per second over the whole recording.", read: (s) => s.fps, digits: 1, unit: "fps", better: "more" },
  { label: "1% low", tip: "Average rate during the slowest 1% of frames. A better sign of smoothness than the average.", read: (s) => s.low_1, digits: 1, unit: "fps", better: "more" },
  { label: "0.1% low", tip: "The same for the slowest 0.1%. Needs a longer recording to mean much.", read: (s) => s.low_01, digits: 1, unit: "fps", better: "more" },
  { label: "Typical frame", tip: "Half of all frames were quicker than this.", read: (s) => s.median_ms, digits: 1, unit: "ms", better: "less" },
  { label: "99% within", tip: "99 of 100 frames took no longer than this.", read: (s) => s.p99_ms, digits: 1, unit: "ms", better: "less" },
  { label: "Longest", tip: "The single slowest frame.", read: (s) => s.worst_ms, digits: 0, unit: "ms", better: "less" },
];

let starting = false;
/** A second press while one is starting does nothing. */
async function record(pid: number) {
  if (starting) return;
  starting = true;
  try { await begin(pid); } finally { starting = false; }
}

/** Starts a recording, asking first for anything it needs. */
async function begin(pid: number, asAdmin = false): Promise<void> {
  const r = await attempt("The recording did not start", () => call<{ needs: "presentmon" | "admin" | null }>("record_start", { pid, asAdmin }));
  if (!r?.needs) return;
  if (r.needs === "presentmon") {
    const yes = await confirm({
      title: "This build does not report frame times", action: "Download and record",
      body: <div className="stack"><p>VI Tweaks can use PresentMon instead, a free tool by Intel that reads them from Windows without touching the game.</p><p>Version 2.6.1 comes from its GitHub release page and has to match a SHA-256 recorded in VI Tweaks. It is kept in VI Tweaks' own folder.</p></div>,
    });
    if (yes && (await attempt("PresentMon was not downloaded", async () => { await call("install_presentmon"); return true; }))) return begin(pid);
  } else {
    const yes = await confirm({
      title: "Windows wants permission for this", action: "Ask Windows",
      body: <p>Reading frame times this way needs administrator rights. Only PresentMon runs with them. It ends when the game closes, or after 30 minutes. Adding your account to Windows' Performance Log Users group avoids the question next time.</p>,
    });
    if (yes) return begin(pid, true);
  }
}

function Metrics({ s, other, fair }: { s: Summary; other?: Summary; fair?: boolean }) {
  if (!other) {
    return (
      <div className="metrics">{METRICS.map((m) => (
        <Tip key={m.label} text={m.tip}><div tabIndex={0}><span>{m.label}</span><b className="num">{fixed(m.read(s), m.digits)}<small> {m.unit}</small></b></div></Tip>
      ))}</div>
    );
  }
  return (
    <table className="table">
      <thead><tr><th /><th className="r">First</th><th className="r">Second</th><th className="r">Change</th></tr></thead>
      <tbody>{METRICS.map((m) => {
        const [a, b] = [m.read(s), m.read(other)];
        const share = a && b != null ? b / a - 1 : null;
        const good = share !== null && Math.abs(share) >= 0.02 ? share > 0 === (m.better === "more") : null;
        return (
          <tr key={m.label}><td><Tip text={m.tip}><span tabIndex={0}>{m.label}</span></Tip></td><td className="r">{fixed(a, m.digits)} {m.unit}</td><td className="r">{fixed(b, m.digits)} {m.unit}</td>
            <td className="r">{share === null ? "–" : `${share > 0 ? "+" : ""}${(share * 100).toFixed(1)}%`}{fair && good !== null && <span style={{ color: good ? "var(--good)" : "var(--bad)" }}> {good ? "better" : "worse"}</span>}</td></tr>
        );
      })}</tbody>
    </table>
  );
}

const pointsOf = (frames: number[]): [number, number][] => { let t = 0; return frames.map((ms) => [(t += ms / 1000), ms]); };
const sensor = (list: SensorSample[], key: Exclude<keyof SensorSample, "t">, scale = 1): [number, number][] => list.flatMap((s) => (s[key] == null ? [] : [[s.t, s[key]! * scale] as [number, number]]));

function Panel({ title, series, unit, digits = 0, height = 90, top, end, cursor, setCursor }: {
  title: string; series: Series[]; unit: string; digits?: number; height?: number; top?: number; end: number; cursor: number | null; setCursor: (t: number | null) => void;
}) {
  const shown = series.filter((s) => s.points.length);
  if (!shown.length) return null;
  return (
    <section className="section" style={{ padding: "14px 0 8px" }}>
      <div className="row between" style={{ marginBottom: 6, minHeight: 20 }}>
        <div className="row" style={{ gap: 14 }}><h3>{title}</h3>{shown.length > 1 && <Legend series={shown} />}</div>
        {cursor !== null && <span className="num small muted">{shown.map((s) => `${shown.length > 1 ? `${s.name} ` : ""}${fixed(valueAt(s.points, cursor), digits)} ${unit}`).join(", ")} at {duration(cursor)}</span>}
      </div>
      <LineChart series={shown} unit={unit} digits={digits} height={height} top={top} xMax={end} cursor={cursor} setCursor={setCursor} label={title} />
    </section>
  );
}

function One({ r }: { r: Recording }) {
  const [cursor, setCursor] = useState<number | null>(null);
  const charts = useMemo(() => ({
    frames: [{ name: "Frame time", color: "var(--series-1)", points: pointsOf(r.frames_ms) }],
    load: [{ name: "Graphics card", color: "var(--series-1)", points: sensor(r.sensors, "gpu_load") }, { name: "Processor", color: "var(--series-2)", points: sensor(r.sensors, "cpu_load") }],
    memory: [{ name: "Card memory", color: "var(--series-1)", points: sensor(r.sensors, "vram_mb", 1 / 1024) }],
    heat: [{ name: "Card temperature", color: "var(--series-1)", points: sensor(r.sensors, "gpu_temp") }],
  }), [r]);
  const top = useMemo(() => steadyTop(r.frames_ms), [r]);
  const end = Math.max(r.summary.seconds, 1);
  const c = r.conditions;
  const shared = { end, cursor, setCursor };
  const facts: [string, string | null][] = [
    ["Graphics card", c.gpu], ["Driver", c.driver], ["Processor", c.cpu], ["Memory", gb(c.ram_mb)], ["Build", [c.build, c.build_version].filter(Boolean).join(" ")],
    ["Console", c.console], ["Output", c.output_size && `${c.output_size}${c.hdr === null ? "" : c.hdr ? ", HDR" : ", SDR"}`], ...Object.entries(c.options),
  ];
  return (
    <>
      <Metrics s={r.summary} />
      {r.summary.seconds < 30 && <div style={{ marginTop: 12 }}><Note>Only {Math.round(r.summary.seconds)} seconds long. A minute or more in the same place gives steadier numbers.</Note></div>}
      {r.missed > 0 && <div style={{ marginTop: 12 }}><Note tone="warn">{r.missed.toLocaleString()} frames went by unrecorded, so the lows may look better than they were.</Note></div>}
      <div style={{ marginTop: 10 }}>
        <Panel title="Time per frame" series={charts.frames} unit="ms" digits={1} height={190} top={top} {...shared} />
        <Panel title="Load" series={charts.load} unit="%" top={100} {...shared} />
        <Panel title="Card memory" series={charts.memory} unit="GB" digits={1} {...shared} />
        <Panel title="Card temperature" series={charts.heat} unit="°C" {...shared} />
      </div>
      <section className="section">
        <h2>Recorded with</h2>
        <p>{sourceText[r.source]}. {r.summary.frames.toLocaleString()} frames, {r.summary.hitches === 1 ? "1 was" : `${r.summary.hitches} were`} longer than 50 ms.{r.summary.rendered_fps != null && ` ${fixed(r.summary.rendered_fps, 1)} a second were drawn by the game, the rest were generated.`}</p>
        <dl className="facts">{facts.filter(([, v]) => v).map(([k, v]) => <div key={k} style={{ display: "contents" }}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
      </section>
    </>
  );
}

/** Finer steps at the slow end, where the rare hitches are. */
const STEPS = [...Array.from({ length: 99 }, (_, i) => i), ...Array.from({ length: 21 }, (_, i) => 99 + i / 20)];
function Two({ a, b }: { a: Recording; b: Recording }) {
  const [diff, setDiff] = useState<{ what: string; a: string; b: string }[] | null>(null);
  useEffect(() => {
    let current = true;
    setDiff(null);
    void attempt("The conditions could not be compared", () => call<NonNullable<typeof diff>>("compare_recordings", { a: a.id, b: b.id })).then((d) => { if (current && d) setDiff(d); });
    return () => void (current = false);
  }, [a.id, b.id]);
  // Two runs never line up second by second, so compare how long their frames took, sorted.
  const spread = useMemo(() => [a, b].map((r, i): Series => {
    const sorted = [...r.frames_ms].sort((x, y) => x - y);
    return { name: i ? "Second" : "First", color: `var(--series-${i + 1})`, points: STEPS.map((at) => [at, sorted[Math.floor(((sorted.length - 1) * at) / 100)]]) };
  }), [a, b]);
  const setup = diff?.filter((d) => d.a !== d.b) ?? [];
  return (
    <>
      <div className="stack" style={{ marginBottom: 14 }}>
        <p className="muted"><b style={{ color: "var(--text)" }}>First:</b> {a.name}, {ago(a.started_at)}. <b style={{ color: "var(--text)" }}>Second:</b> {b.name}, {ago(b.started_at)}.</p>
        {setup.length > 0 ? (
          <Note tone="warn"><b>{setup.length === 1 ? "One thing was" : `${setup.length} things were`} different, so the change below may not come from what you meant to test.</b>
            <table className="table" style={{ marginTop: 6 }}><tbody>{setup.map((d) => <tr key={d.what}><td>{d.what}</td><td>{d.a || "not recorded"}</td><td>{d.b || "not recorded"}</td></tr>)}</tbody></table></Note>
        ) : diff && <Note>Recorded with the same setup. The numbers still only compare if both runs show the same place and time of day.</Note>}
      </div>
      <Metrics s={a.summary} other={b.summary} fair={setup.length === 0} />
      <section className="section">
        <div className="row between"><h2 className="plain">How long frames took, quickest to slowest</h2><Legend series={spread} /></div>
        <p className="muted" style={{ marginBottom: 8 }}>Lower is better. A line that shoots up on the right means stutter.</p>
        <LineChart series={spread} unit="ms" height={230} xMax={100} xLabel={(x) => `${x}%`} label="Frame times from quickest to slowest" />
      </section>
    </>
  );
}

const line = (r: RecordingInfo) => [r.name, ...METRICS.map((m) => `${m.label}: ${fixed(m.read(r.summary), m.digits)} ${m.unit}`), `${r.conditions.gpu}, driver ${r.conditions.driver}`].join("\n");

export function Performance() {
  const running = useApp((s) => s.live.running);
  const now = useApp((s) => s.live.recording);
  const saved = useApp((s) => s.lastRecording);
  const [list, setList] = useState<RecordingInfo[] | null>(null);
  const [open, setOpen] = useState<number | null>(null);
  const [against, setAgainst] = useState<number | null>(null);
  const [full, setFull] = useState<Record<number, Recording>>({});
  const [mode, setMode] = useState<"one" | "two">("one");
  const [naming, setNaming] = useState<{ id: number; name: string } | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    const l = (await attempt("Your recordings could not be read", () => call<RecordingInfo[]>("recordings"))) ?? [];
    setList(l);
    setOpen((o) => (l.some((r) => r.id === o) ? o : l[0]?.id ?? null));
    setAgainst((o) => (l.some((r) => r.id === o) ? o : null));
  }, []);
  useEffect(() => { void load().then(() => saved && setOpen(saved)); }, [load, saved]);
  useEffect(() => {
    for (const id of [open, mode === "two" ? against : null]) {
      if (id && !full[id]) void attempt("That recording could not be read", () => call<Recording>("recording", { id })).then((r) => r && setFull((f) => ({ ...f, [id]: r })));
    }
  }, [open, against, mode, full]);

  const toggle = async () => {
    setBusy(true);
    if (now) await stopRecording();
    else if (running[0]) await record(running[0].pid);
    setBusy(false);
  };
  const remove = async (r: RecordingInfo) => {
    if (!(await confirm({ title: `Delete “${r.name}”?`, body: <p>The frame times are deleted for good.</p>, action: "Delete", danger: true }))) return;
    if (await attempt("It was not deleted", async () => { await call("delete_recording", { id: r.id }); return true; })) void load();
  };
  const rename = async () => {
    const { id, name } = naming!;
    setNaming(null);
    if (!name.trim()) return;
    await attempt("It was not renamed", () => call("rename_recording", { id, name: name.trim() }));
    setFull(({ [id]: _, ...rest }) => rest);
    void load();
  };
  const save = async (r: RecordingInfo) => { if (await attempt("The file was not saved", () => call<boolean>("export_recording", { id: r.id, name: r.name }))) toast("good", "Frame times saved"); };
  const pick = (id: number) => {
    if (mode === "one") setOpen(id);
    else if (id === open) { if (against) { setOpen(against); setAgainst(null); } }
    else setAgainst(id === against ? null : id);
  };
  const button = (
    <Button kind={now ? "danger-solid" : "primary"} icon={now ? Square : Circle} busy={busy} onClick={() => void toggle()} blocked={!now && !running.length && "Start a build first, then record while you play"}>
      {now ? `Stop, ${duration(now.seconds)}` : "Record"}
    </Button>
  );
  const a = open ? full[open] : null;
  const b = against ? full[against] : null;
  return (
    <>
      <Head title="Performance" actions={button}>{now ? `Recording ${get().live.running.find((r) => r.pid === now.pid)?.build_name ?? "the game"}. ${now.frames.toLocaleString()} frames so far.` : "Every frame is timed, so short hitches show up. Compare two recordings to see what a change really did."}</Head>
      {!list ? <Loading>Reading your recordings</Loading> : !list.length ? (
        <Empty title="No recordings yet" actions={button}>Start a build, go to a busy spot and record for a minute. Then change one option and record the same spot again.</Empty>
      ) : (
        <div className="page-body flush">
          <div style={{ width: 264, flex: "none", display: "flex", flexDirection: "column", borderRight: "1px solid var(--line)" }}>
            <div style={{ padding: "10px 14px", borderBottom: "1px solid var(--line)" }}>
              <Segments label="View" value={mode} change={setMode} choices={[{ value: "one", label: "One recording" }, { value: "two", label: "Compare two", blocked: list.length < 2 && "Record a second one first" }]} />
            </div>
            <div role="list" aria-label="Recordings" style={{ overflowY: "auto", flex: 1 }}>
              {list.map((r) => {
                const place = r.id === open ? "First" : mode === "two" && r.id === against ? "Second" : null;
                return (
                  <RightClick key={r.id} items={[
                    { label: "Rename", icon: Pencil, run: () => setNaming({ id: r.id, name: r.name }) }, { label: "Copy the numbers", icon: Copy, run: () => void copy(line(r)) },
                    { label: "Save frame times", icon: FileDown, run: () => void save(r) }, "-", { label: "Delete", icon: Trash2, danger: true, run: () => void remove(r) },
                  ]}>
                    <button className="list-row" style={{ padding: "9px 14px 9px 18px" }} aria-pressed={!!place} onClick={() => pick(r.id)}>
                      <div className="grow"><div className="clip"><b>{r.name}</b></div><div className="dim small clip">{ago(r.started_at)}, {duration(r.summary.seconds)}</div></div>
                      {mode === "two" && place ? <Tag tone={undefined}>{place}</Tag> : <span className="num">{fixed(r.summary.fps)} <span className="dim small">fps</span></span>}
                    </button>
                  </RightClick>
                );
              })}
            </div>
          </div>
          <div className="split-main" style={{ padding: "16px 24px 28px" }}>
            {mode === "two" ? (a && b ? <Two a={a} b={b} /> : against ? <Loading /> : <p className="muted">Pick a second recording on the left.</p>) : !a ? <Loading /> : (
              <>
                <div className="row between" style={{ marginBottom: 12 }}>
                  <div className="grow"><h2 className="plain clip" style={{ fontSize: 15 }}>{a.name}</h2><p className="dim small">{a.build_name}, {new Date(a.started_at).toLocaleString()}</p></div>
                  <IconButton label="Rename" icon={Pencil} onClick={() => setNaming({ id: a.id, name: a.name })} /><IconButton label="Copy the numbers" icon={Copy} onClick={() => void copy(line(a))} />
                  <IconButton label="Save frame times as CSV" icon={FileDown} onClick={() => void save(a)} /><IconButton label="Delete" icon={Trash2} onClick={() => void remove(a)} />
                </div>
                <One r={a} />
              </>
            )}
          </div>
        </div>
      )}
      <Dialog title="Rename recording" open={!!naming} close={() => setNaming(null)} foot={<><Button onClick={() => setNaming(null)}>Cancel</Button><Button kind="primary" blocked={!naming?.name.trim() && "Give it a name first"} onClick={() => void rename()}>Rename</Button></>}>
        <input className="input" autoFocus maxLength={80} aria-label="Name" value={naming?.name ?? ""} onChange={(e) => setNaming((n) => n && { ...n, name: e.target.value })} onKeyDown={(e) => e.key === "Enter" && void rename()} />
      </Dialog>
    </>
  );
}
