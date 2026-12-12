import { Copy, Ellipsis, FolderOpen, Play, Plus, RefreshCw, RotateCcw, ScrollText } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { chooseBuild } from "@/app/frame";
import { copy, startBlocked, startBuild } from "@/lib/actions";
import { call, openUrl, reveal } from "@/lib/api";
import { sentence } from "@/lib/format";
import { attempt, editConfig, launchFor, review, runningFor, scan, set, toast, useApp, useBuild } from "@/lib/store";
import type { Applies, Build, BuildDetail, LogReport, Option, Plan, Report, Start } from "@/lib/types";
import { Button, Empty, Head, IconButton, Loading, Menu, Note, RightClick, SearchBox, Segments, Select, Setting, Switch, Tag, Tip } from "@/ui";

const sureness: Record<Build["confidence"], { tone: "good" | "warn" | "info"; text: string; tip: string }> = {
  confirmed: { tone: "good", text: "Confirmed by you", tip: "You told VI Tweaks which build this is." },
  high: { tone: "good", text: "Identified", tip: "Several independent signs inside the program point to this build." },
  medium: { tone: "info", text: "Probably right", tip: "The signs point to this build, but not all of them agree." },
  low: { tone: "warn", text: "Unsure", tip: "Too few signs to be sure. Check Identity and correct it if needed." },
};
const when: Record<Applies, string> = {
  "at-once": "Takes effect at once", "at-once-with-reload": "Takes effect after a short reload", "next-start": "Takes effect the next time you start the build", unknown: "The build does not say when this takes effect",
};
/** Select needs a value, and an empty one is not allowed. */
const NONE = "(none)";
const keyOf = (o: { section: string | null; key: string }) => `${o.section ?? ""}/${o.key}`;

function OptionControl({ o, value, change }: { o: Option; value: string; change: (v: string) => void }) {
  const changed = value !== o.current;
  const set = new Set(o.values.map((v) => v.toLowerCase()));
  const plain = set.size === 3 && set.has("default") && set.has("on") && set.has("off");
  if (o.values.length) {
    return <Select label={o.label} value={value} changed={changed} change={change} choices={o.values.map((v) => ({ value: v, label: v === "default" ? (plain ? "Build decides" : "Default") : v }))} />;
  }
  return (
    <input className="input" style={{ width: 140, borderColor: changed ? "var(--accent)" : undefined }} aria-label={o.label} spellCheck={false} value={value}
      placeholder={o.range ? `${o.range[0]} to ${o.range[1]}` : "default"} onChange={(e) => change(e.target.value)} />
  );
}

const inRange = (o: Option, v: string) => !o.range || v === "" || v === "default" || (Number(v) >= o.range[0] && Number(v) <= o.range[1]);

function Options({ build, detail, reload }: { build: Build; detail: BuildDetail; reload: () => void }) {
  const running = useApp((s) => !!runningFor(s, build.id));
  const asked = useApp((s) => s.find);
  const [find, setFind] = useState(asked);
  const [edits, setEdits] = useState<Record<string, string>>({});
  const [only, setOnly] = useState<"all" | "changed">("all");
  useEffect(() => { if (asked) { setFind(asked); setOnly("all"); set({ find: "" }); } }, [asked]);
  const { settings } = detail;
  const groups = useMemo(() => {
    const words = find.toLowerCase().split(/\s+/).filter(Boolean);
    const out = new Map<string, Option[]>();
    for (const o of settings.options) {
      const text = `${o.label} ${o.key} ${o.about} ${o.group}`.toLowerCase();
      if (!words.every((w) => text.includes(w))) continue;
      if (only === "changed" && o.current === "default" && !(keyOf(o) in edits)) continue;
      out.set(o.group, [...(out.get(o.group) ?? []), o]);
    }
    return [...out];
  }, [settings, find, only, edits]);
  const pending = settings.options.filter((o) => keyOf(o) in edits && edits[keyOf(o)] !== o.current);
  const wrong = pending.filter((o) => !inRange(o, edits[keyOf(o)]));
  const change = (o: Option, v: string) => setEdits((e) => ({ ...e, [keyOf(o)]: v }));

  if (!settings.options.length) {
    return <Empty title="No options to show" actions={build.repo && <Button onClick={() => void openUrl(`https://github.com/${build.repo}`)}>Open the project page</Button>}>{settings.reason ?? "This build does not describe its options."}</Empty>;
  }
  const save = async () => {
    const changes = pending.map((o) => ({ section: o.section, key: o.key, value: edits[keyOf(o)] || "default" }));
    const label = pending.length === 1 ? `${pending[0].label}: ${changes[0].value}` : `Change ${pending.length} options`;
    const plan = await attempt("The changes were not prepared", () => call<Plan>("plan_settings", { buildId: build.id, changes, label }));
    if (plan && (await review(plan))) { setEdits({}); reload(); }
  };
  return (
    <>
      <div className="row" style={{ padding: "12px 24px", borderBottom: "1px solid var(--line)" }}>
        <div style={{ width: 280 }}><SearchBox label={`Search ${settings.options.length} options`} value={find} change={setFind} /></div>
        <Segments label="Show" value={only} change={setOnly} choices={[{ value: "all", label: "All" }, { value: "changed", label: "Changed from default" }]} />
        <div className="grow" />
        {pending.length > 0 && <Button kind="quiet" onClick={() => setEdits({})}>Discard</Button>}
        <Button kind={pending.length ? "primary" : "default"} onClick={() => void save()}
          blocked={running ? "Close the build first. It rewrites this file while it runs." : wrong.length ? `${wrong[0].label} is outside its range` : !pending.length && "Change an option first"}>
          {pending.length ? `Save ${pending.length === 1 ? "1 change" : `${pending.length} changes`}` : "Save"}
        </Button>
      </div>
      <div className="split-main" style={{ padding: "0 24px 24px" }}>
        {settings.source === "matched-by-name" && <div style={{ marginTop: 14 }}><Note>The descriptions come from this project's published options. Only options found inside your copy of the program are listed.</Note></div>}
        {!settings.file_exists && <div style={{ marginTop: 14 }}><Note>This build has not written its settings file yet. Saving here creates it.</Note></div>}
        {groups.map(([group, list]) => (
          <section key={group} className="section" style={{ borderTop: 0, paddingBottom: 0 }}>
            <h2>{sentence(group)}</h2>
            {list.map((o) => {
              const value = edits[keyOf(o)] ?? o.current;
              return (
                <Setting key={keyOf(o)} title={<Tip text={`${when[o.applies]}.${o.variable ? ` ${o.variable} overrides it.` : ""}`}><span tabIndex={0}>{o.label}</span></Tip>}
                  about={<>{o.about}{o.no_effect && <> <Tag tone="warn">The project says this has no effect</Tag></>}{o.untested && <> <Tag tone="warn">Untested by the project</Tag></>}{!inRange(o, value) && <> <Tag tone="bad">Use {o.range![0]} to {o.range![1]}</Tag></>}</>}>
                  <div className="row">
                    {value !== "default" && <IconButton small label="Back to default" icon={RotateCcw} onClick={() => change(o, "default")} />}
                    <OptionControl o={o} value={value} change={(v) => change(o, v)} />
                  </div>
                </Setting>
              );
            })}
          </section>
        ))}
        {!groups.length && <Empty title="No option matches">{only === "changed" ? "Everything is at its default." : "Try a shorter search."}</Empty>}
      </div>
    </>
  );
}

function Starting({ build, detail }: { build: Build; detail: BuildDetail }) {
  const config = useApp((s) => s.config);
  const options = launchFor(config, build.id);
  const change = (patch: Partial<typeof options>) => void editConfig((c) => ({ ...c, launch: { ...c.launch, [build.id]: { ...launchFor(c, build.id), ...patch } } }));
  const budget = String(options.stream_budget_mb ?? "game");
  const larp = build.launch === "larp";
  const line = detail.command && [detail.command.exe, ...detail.command.args].map((a) => (/\s/.test(a) ? `"${a}"` : a)).join(" ");
  return (
    <div className="split-main" style={{ padding: "10px 24px 24px" }}>
      <Setting title="Console to act as" about="Series S lowers the game's own quality targets and needs less graphics memory.">
        <Segments label="Console to act as" value={options.console} change={(console) => change({ console })} choices={[{ value: "series-x", label: "Series X" }, { value: "series-s", label: "Series S" }]} />
      </Setting>
      <Setting title="Fill the screen without a border" about="Applied once the game window appears. Switching to other windows stays quick.">
        <Switch label="Fill the screen without a border" on={options.borderless} change={(borderless) => change({ borderless })} />
      </Setting>
      {larp && <Setting title="Skip the intro" about="Goes straight to the menu on builds that support it."><Switch label="Skip the intro" on={options.skip_intro} change={(skip_intro) => change({ skip_intro })} /></Setting>}
      {larp && (
        <Setting title="Streaming memory" about="How much graphics memory the world may use for streaming. Lower it if you run out of memory.">
          <Select label="Streaming memory" value={budget} change={(v) => change({ stream_budget_mb: v === "game" ? null : Number(v) })}
            choices={[{ value: "game", label: "Game decides" }, ...[2048, 3072, 4096, 6144, 8192].map((n) => ({ value: String(n), label: `${n / 1024} GB` }))]} />
        </Setting>
      )}
      <Setting title="Live picture controls" about={
        detail.can.live_look === "native" ? "Built into this build. Nothing needs to be loaded." :
        detail.can.live_look === "hook" ? "Loads the VI Tweaks library into this build so the Picture and HDR pages can work while you play." :
        "This build has no way to load the VI Tweaks library, so the Picture and HDR pages cannot change it."}>
        <Switch label="Live picture controls" on={detail.can.live_look === "native" || (detail.can.live_look === "hook" && options.use_hook)} disabled={detail.can.live_look !== "hook"} change={(use_hook) => change({ use_hook })} />
      </Setting>
      <section className="section">
        <h2>What will be run</h2>
        {line ? (
          <div className="stack">
            <div className="note"><code className="grow selectable" style={{ overflowWrap: "anywhere" }}>{line}</code><IconButton small label="Copy" icon={Copy} onClick={() => void copy(line)} /></div>
            {Object.keys(detail.command!.env).length > 0 && <dl className="facts">{Object.entries(detail.command!.env).map(([k, v]) => <div key={k} style={{ display: "contents" }}><dt className="mono">{k}</dt><dd className="mono">{v}</dd></div>)}</dl>}
            {detail.command!.notes.map((n) => <Note key={n} tone="warn">{n}</Note>)}
          </div>
        ) : <p className="muted">VI Tweaks does not know how to start this build.</p>}
      </section>
    </div>
  );
}

function Identity({ build }: { build: Build }) {
  const families = useApp((s) => s.families);
  const override = useApp((s) => s.config.build_overrides[build.id]);
  const community = useApp((s) => s.community?.builds);
  const correct = async (patch: { family?: string | null; portwatch_id?: string | null; confirmed?: boolean } | null) => {
    const next = patch && { ...(override ?? { family: null, portwatch_id: null, confirmed: false }), ...patch };
    const report = await attempt("The correction was not saved", () => call<Report>("correct_build", { buildId: build.id, correction: next }));
    if (!report) return;
    const { config } = await call<Start>("start");
    set({ report, config });
    toast("good", patch ? "Saved your correction" : "Back to automatic detection");
  };
  const places = ([["build", "Program", build.exe_path], ["settings", "Options file", build.paths.settings], ["data", "Saves and data", build.paths.data], ["cache", "Shader cache", build.paths.cache], ["logs", "Logs", build.paths.logs], ["shader-replace", "Replacement shaders", build.paths.shader_replace]] as const).filter(([, , p]) => p);
  const mine = build.evidence.filter((e) => e.family === build.family);
  const other = build.evidence.filter((e) => e.family !== build.family);
  return (
    <div className="split-main" style={{ padding: "0 24px 24px" }}>
      <Setting title="This build is" about="Detected from what is inside the program. Correct it here if it is wrong.">
        <Select label="This build is" value={build.family} change={(family) => void correct({ family, confirmed: true })} choices={families.map((f) => ({ value: f.id, label: f.name }))} />
        {override ? <Button onClick={() => void correct(null)}>Use automatic detection</Button> : build.confidence !== "confirmed" && <Button onClick={() => void correct({ family: build.family, confirmed: true })}>This is right</Button>}
      </Setting>
      <Setting title="Compare with community reports for" about="Used to show PortWatch results next to your build.">
        <Select label="Community entry" value={build.portwatch_id || NONE} change={(v) => void correct({ portwatch_id: v === NONE ? "" : v })} choices={[{ value: NONE, label: "Nothing" }, ...(community?.data ?? []).map((c) => ({ value: c.id, label: c.name }))]} />
      </Setting>
      <section className="section">
        <h2>Why VI Tweaks thinks so</h2>
        <ul className="stack" style={{ gap: 4, marginTop: 6 }}>{mine.map((e) => <li key={e.detail} className="muted selectable">{e.detail}</li>)}{!mine.length && <li className="muted">Nothing inside the program points to a known build.</li>}</ul>
        {other.length > 0 && <p className="dim small" style={{ marginTop: 10 }}>It also mentions {[...new Set(other.map((e) => families.find((f) => f.id === e.family)?.name ?? e.family))].join(", ")}, which is common because these projects share code.</p>}
      </section>
      <section className="section">
        <h2>Where things are</h2>
        <p>{build.paths.found_by}</p>
        {places.map(([place, name, path]) => (
          <div key={place} className="row" style={{ padding: "5px 0" }}>
            <span style={{ width: 150 }} className="muted">{name}</span><span className="grow mono selectable clip" title={path!}>{path}</span>
            <IconButton small label="Copy path" icon={Copy} onClick={() => void copy(path!)} /><IconButton small label="Show in Explorer" icon={FolderOpen} onClick={() => void attempt("Explorer could not open it", () => reveal(place, build.id))} />
          </div>
        ))}
      </section>
      {build.components.length > 0 && (
        <section className="section">
          <h2>Libraries beside it</h2>
          <table className="table" style={{ marginTop: 4 }}><tbody>{build.components.map((c) => <tr key={c.path}><td>{c.label}</td><td className="r">{c.version ?? "version not stated"}</td></tr>)}</tbody></table>
        </section>
      )}
      <Leftovers build={build} />
    </div>
  );
}

function Leftovers({ build }: { build: Build }) {
  const [plan, setPlan] = useState<Plan | null>(null);
  useEffect(() => { setPlan(null); call<Plan | null>("plan_cleanup", { buildId: build.id }).then(setPlan, () => {}); }, [build.id]);
  if (!plan) return null;
  return (
    <section className="section">
      <h2>Left behind by an older VI Tweaks</h2>
      <p>An earlier version put an “HDR bridge” here that never did anything. It can be removed.</p>
      <Button onClick={async () => { if (await review(plan)) setPlan(null); }}>Review and remove</Button>
    </section>
  );
}

function Output({ build }: { build: Build }) {
  const [text, setText] = useState<string | null>();
  const [report, setReport] = useState<LogReport | null>();
  const load = useCallback(() => {
    void attempt("The output could not be read", () => call<string | null>("build_output", { buildId: build.id })).then((t) => setText(t ?? null));
    void attempt("The log could not be read", () => call<LogReport | null>("log_report", { buildId: build.id })).then((r) => setReport(r ?? null));
  }, [build.id]);
  useEffect(load, [load]);
  if (text === undefined || report === undefined) return <Loading>Reading logs</Loading>;
  return (
    <div className="split-main" style={{ padding: "0 24px 24px" }}>
      <section className="section">
        <div className="row between"><h2 className="plain">Known problems in the newest log</h2><div className="row"><Button small icon={RefreshCw} onClick={load}>Read again</Button>{build.paths.logs && <Button small icon={ScrollText} onClick={() => void attempt("Explorer could not open it", () => reveal("logs", build.id))}>Open logs</Button>}</div></div>
        {!report ? <p className="muted">This build has not written a log yet.</p> : report.problems.length ? (
          <div className="stack" style={{ marginTop: 8 }}>{report.problems.map((p) => <Note key={p.title} tone="warn"><b>{p.title}</b>{p.count > 1 && <span className="dim"> {p.count} times</span>}<p>{p.advice}</p><code className="selectable dim" style={{ overflowWrap: "anywhere" }}>{p.line}</code></Note>)}</div>
        ) : <p className="muted">None of the problems VI Tweaks knows about.{report.partial && " Only the end of the log was read, because it is very large."}</p>}
      </section>
      <section className="section">
        <h2>Printed by the last start from VI Tweaks</h2>
        {text ? <pre className="note mono selectable" style={{ display: "block", whiteSpace: "pre-wrap", overflowWrap: "anywhere", maxHeight: 420, overflowY: "auto" }}>{text}</pre> : <p className="muted">Nothing yet. Output shows up here after you start this build from VI Tweaks.</p>}
      </section>
    </div>
  );
}

type Tab = "options" | "starting" | "identity" | "output";

export function Builds() {
  const report = useApp((s) => s.report);
  const scanning = useApp((s) => s.scanning);
  const running = useApp((s) => s.live.running);
  const launch = useApp((s) => s.config.launch);
  const build = useBuild();
  const [tab, setTab] = useState<Tab>("options");
  const [detail, setDetail] = useState<BuildDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = useCallback(() => {
    if (!build) return;
    setError(null);
    call<BuildDetail>("build_detail", { buildId: build.id }).then(setDetail, (e) => setError(String(e)));
  }, [build]);
  useEffect(() => { setDetail(null); load(); }, [build?.id]);
  useEffect(load, [launch, load]);
  const add = async () => {
    const r = await attempt("That build was not added", () => call<Report | null>("add_build"));
    if (r) { set({ report: r }); chooseBuild(r.builds.at(-1)!.id); }
  };
  const tools = <><Button icon={Plus} onClick={() => void add()}>Add a build</Button><Button icon={RefreshCw} busy={scanning} onClick={() => void scan()}>{scanning ? "Scanning" : "Scan"}</Button></>;
  if (!report.builds.length) {
    return <><Head title="Builds" /><Empty title={scanning ? "Looking for builds" : "No builds found"} actions={tools}>{scanning ? "This reads a few well-known folders and the ones you added. It takes a few seconds." : "Point VI Tweaks at a build's program, or add its folder in Settings and scan again."}</Empty></>;
  }
  return (
    <>
      <Head title="Builds" actions={tools}>{report.builds.length === 1 ? "1 build" : `${report.builds.length} builds`} on this PC. The one you pick here is used on every page.</Head>
      <div className="page-body flush">
        <div role="list" aria-label="Builds" style={{ width: 272, flex: "none", overflowY: "auto", borderRight: "1px solid var(--line)" }}>
          {report.builds.map((b) => (
            <RightClick key={b.id} items={[
              { label: "Use and start", icon: Play, blocked: !!running.length, run: () => { chooseBuild(b.id); void startBuild(b); } },
              { label: "Show in Explorer", icon: FolderOpen, run: () => void attempt("Explorer could not open it", () => reveal("build", b.id)) },
              { label: "Copy path", icon: Copy, run: () => void copy(b.exe_path) },
            ]}>
              <button className="list-row" style={{ paddingLeft: 18, paddingRight: 14 }} aria-pressed={b.id === build?.id} onClick={() => chooseBuild(b.id)}>
                <div className="grow">
                  <div className="row between"><b className="clip">{b.name}</b>{running.some((r) => r.build_id === b.id) && <Tag tone="good">Running</Tag>}</div>
                  <div className="dim small clip">{[b.version, b.confidence === "low" && "unsure"].filter(Boolean).join(", ") || "Version not stated"}</div>
                </div>
              </button>
            </RightClick>
          ))}
        </div>
        {build ? (
          <div className="grow" style={{ display: "flex", flexDirection: "column", minHeight: 0 }}>
            <div className="row" style={{ padding: "14px 24px 12px", borderBottom: "1px solid var(--line)" }}>
              <div className="grow">
                <div className="row"><h2 className="plain" style={{ fontSize: 15 }}>{build.name}</h2><Tag tone={sureness[build.confidence].tone} tip={sureness[build.confidence].tip}>{sureness[build.confidence].text}</Tag></div>
                <p className="dim small clip">{build.family_name}{build.version && ` ${build.version}`}{build.note && `. ${build.note}`}</p>
              </div>
              <Segments label="Section" value={tab} change={setTab} choices={[{ value: "options", label: "Options" }, { value: "starting", label: "Starting" }, { value: "identity", label: "Identity" }, { value: "output", label: "Output" }]} />
              <Menu items={[
                { label: "Show in Explorer", icon: FolderOpen, run: () => void attempt("Explorer could not open it", () => reveal("build", build.id)) },
                { label: "Copy path", icon: Copy, run: () => void copy(build.exe_path) },
                !!build.repo && { label: "Open the project page", run: () => void openUrl(`https://github.com/${build.repo}`) },
              ]}><Button kind="quiet" icon={Ellipsis} aria-label="More" /></Menu>
            </div>
            {startBlocked(build) && !running.length && <div style={{ padding: "12px 24px 0" }}><Note tone="warn">{startBlocked(build)}.</Note></div>}
            {error ? <Empty title="This build's options could not be read" actions={<Button onClick={load}>Try again</Button>}>{error}</Empty> : !detail ? <Loading>Reading the build</Loading> :
              tab === "options" ? <Options key={build.id} build={build} detail={detail} reload={load} /> : tab === "starting" ? <Starting build={build} detail={detail} /> :
              tab === "identity" ? <Identity build={build} /> : <Output build={build} />}
          </div>
        ) : <Empty title="Choose a build">Pick one on the left to see its options.</Empty>}
      </div>
    </>
  );
}
