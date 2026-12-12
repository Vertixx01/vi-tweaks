import { Activity, Copy, Download, Ellipsis, FolderOpen, Play, Plus, RefreshCw, ScrollText } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { chooseBuild } from "@/app/frame";
import { consoles, copy, startBlocked, startBuild } from "@/lib/actions";
import { call, openUrl, reveal } from "@/lib/api";
import { ago, bytes, fixed, sentence } from "@/lib/format";
import { attempt, checkUpdates, DEFAULT_PERF_HUD, editConfig, go, launchFor, review, runningFor, scan, set, toast, useApp, useBuild } from "@/lib/store";
import type { Build, BuildDetail, Crash, Display, InstallOutcome, LaunchOptions, LogReport, Option, PerfHudOptions, Plan, Report, Start, ViTweaksBuildStatus } from "@/lib/types";
import { Button, Empty, Head, IconButton, Loading, Menu, Note, RightClick, SearchBox, Segments, Select, Setting, Switch, Tag } from "@/ui";
import { Dialog } from "@/ui/layers";
import { OutputLog } from "@/ui/log";
import { Controls } from "./Controls";
import { JobBar, runJob } from "./job";
import { keyOf, OptionRow, SaveEdits, useEdits } from "./options";

const sureness: Record<Build["confidence"], { tone: "good" | "warn" | "info"; text: string; tip: string }> = {
  confirmed: { tone: "good", text: "Confirmed by you", tip: "You told VI Tweaks which build this is." },
  high: { tone: "good", text: "Identified", tip: "Several independent signs inside the program point to this build." },
  medium: { tone: "info", text: "Probably right", tip: "The signs point to this build, but not all of them agree." },
  low: { tone: "warn", text: "Unsure", tip: "Too few signs to be sure. Check Identity and correct it if needed." },
};
const screenName = (d: Display) => `${d.name || "Screen"}, ${d.width}×${d.height}`;
/** Select needs a value, and an empty one is not allowed. */
const NONE = "(none)";
function Options({ build, detail, reload }: { build: Build; detail: BuildDetail; reload: () => void }) {
  const running = useApp((s) => !!runningFor(s, build.id));
  const asked = useApp((s) => s.find);
  const [find, setFind] = useState(asked);
  const edits = useEdits(detail, reload);
  const [only, setOnly] = useState<"all" | "changed">("all");
  useEffect(() => { if (asked) { setFind(asked); setOnly("all"); set({ find: "" }); } }, [asked]);
  const { settings } = detail;
  const groups = useMemo(() => {
    const words = find.toLowerCase().split(/\s+/).filter(Boolean);
    const out = new Map<string, Option[]>();
    for (const o of settings.options) {
      const text = `${o.label} ${o.key} ${o.about} ${o.group}`.toLowerCase();
      if (!words.every((w) => text.includes(w))) continue;
      if (only === "changed" && o.current === "default" && !(keyOf(o) in edits.values)) continue;
      out.set(o.group, [...(out.get(o.group) ?? []), o]);
    }
    return [...out];
  }, [settings, find, only, edits.values]);

  if (!settings.options.length) {
    return <Empty title="No options to show" actions={build.repo && <Button onClick={() => void openUrl(`https://github.com/${build.repo}`)}>Open the project page</Button>}>{settings.reason ?? "This build does not describe its options."}</Empty>;
  }
  return (
    <>
      <div className="row" style={{ padding: "12px 24px", borderBottom: "1px solid var(--line)" }}>
        <div style={{ width: 280 }}><SearchBox label={`Search ${settings.options.length} options`} value={find} change={setFind} /></div>
        <Segments label="Show" value={only} change={setOnly} choices={[{ value: "all", label: "All" }, { value: "changed", label: "Changed from default" }]} />
        <div className="grow" />
        <SaveEdits edits={edits} detail={detail} running={running} />
      </div>
      <div className="split-main" style={{ padding: "0 24px 24px" }}>
        {settings.source === "matched-by-name" && <div style={{ marginTop: 14 }}><Note>The descriptions come from this project's published options. Only options found inside your copy of the program are listed.</Note></div>}
        {!settings.file_exists && <div style={{ marginTop: 14 }}><Note>This build has not written its settings file yet. Saving here creates it.</Note></div>}
        {groups.map(([group, list]) => (
          <section key={group} className="section" style={{ borderTop: 0, paddingBottom: 0 }}>
            <h2>{sentence(group)}</h2>
            {list.map((o) => <OptionRow key={keyOf(o)} o={o} edits={edits} />)}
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
  const displays = useApp((s) => s.hardware?.displays)?.filter((d) => d.id) ?? [];
  const screens = [{ value: NONE, label: "Where the build puts it" }, ...displays.map((d) => ({ value: d.id, label: screenName(d) }))];
  if (options.screen && !displays.some((d) => d.id === options.screen!.id)) screens.push({ value: options.screen.id, label: `${options.screen.name || "Another screen"} (not connected)` });
  const budget = String(options.stream_budget_mb ?? "game");
  const larp = build.launch === "larp";
  const line = detail.command && [detail.command.exe, ...detail.command.args].map((a) => (/\s/.test(a) ? `"${a}"` : a)).join(" ");
  return (
    <div className="split-main" style={{ padding: "10px 24px 24px" }}>
      <Setting title="Console to act as" about="Series S lowers the game's own quality targets and needs less graphics memory.">
        <Segments label="Console to act as" value={options.console} change={(console) => change({ console })} choices={consoles} />
      </Setting>
      <Setting title="Fill the screen without a border" about="Applied once the game window appears. Switching to other windows stays quick.">
        <Switch label="Fill the screen without a border" on={options.borderless} change={(borderless) => change({ borderless })} />
      </Setting>
      <Setting title="Screen to open on" about="Moves the window there once it appears. If that screen is not connected, the window stays where it opened.">
        <Select label="Screen to open on" value={options.screen?.id ?? NONE} choices={screens} change={(id) => { const d = displays.find((x) => x.id === id); change({ screen: d ? { id, name: d.name || screenName(d) } : id === NONE ? null : options.screen }); }} />
      </Setting>
      {larp && <Setting title="Skip the intro" about="Goes straight to the menu on builds that support it."><Switch label="Skip the intro" on={options.skip_intro} change={(skip_intro) => change({ skip_intro })} /></Setting>}
      {larp && (
        <Setting title="Streaming memory" about="How much graphics memory the world may use for streaming. Lower it if you run out of memory.">
          <Select label="Streaming memory" value={budget} change={(v) => change({ stream_budget_mb: v === "game" ? null : Number(v) })}
            choices={[{ value: "game", label: "Game decides" }, ...[2048, 3072, 4096, 6144, 8192].map((n) => ({ value: String(n), label: `${n / 1024} GB` }))]} />
        </Setting>
      )}
      {detail.can.perf_overlay && (
        <Setting title="Performance display" about="The build's own panel in the top left corner: frame rate, the rate with frame generation in brackets, and frame time. Full adds a frame graph, the slowest frames, and processor, card and memory use. F9 switches it while you play.">
          <Segments label="Performance display" value={options.perf_overlay} change={(perf_overlay) => change({ perf_overlay })} choices={[{ value: "off", label: "Off" }, { value: "simple", label: "Simple" }, { value: "full", label: "Full" }]} />
        </Setting>
      )}
      <PerfHudControls build={build} detail={detail} />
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

/** Says a newer release exists and links to it. Getting it is up to the user. */
function NewVersion({ build }: { build: Build }) {
  const u = useApp((s) => s.updates?.builds.find((x) => x.build_id === build.id));
  if (!u?.newer) return null;
  return (
    <div style={{ padding: "12px 24px 0" }}><Note>
      <div className="row between">
        <span><b>{u.project} {u.tag}</b> is out{u.published_at && `, released ${ago(u.published_at)}`}. {u.based_on ? `Your build is based on ${build.version}.` : `You have ${build.version}.`}</span>
        <Button small onClick={() => void openUrl(u.url)}>Open its page</Button>
      </div>
    </Note></div>
  );
}

function Crashes({ list, buildId }: { list: Crash[]; buildId: string }) {
  const entry = (c: Crash) => (
    <div className="stack" style={{ gap: 4 }}>
      <p><b>{c.title}</b> <span className="dim">{c.unix ? ago(c.unix * 1000) : "at an unknown time"}</span></p>
      <p>{c.advice}</p>
      <details><summary className="small">What the build wrote</summary><code className="selectable dim" style={{ overflowWrap: "anywhere" }}>{[c.line, ...c.said].join("\n")}</code></details>
    </div>
  );
  const [last, ...older] = list;
  return (
    <Note tone="warn">
      <p className="small dim">Last crash this build recorded</p>
      {entry(last)}
      <div className="row">
        <Button small icon={FolderOpen} onClick={() => void attempt("Explorer could not open it", () => reveal("crashes", buildId))}>Show the file</Button>
        {/shader memory/i.test(last.advice) && <Button small onClick={() => go("shaders")}>Open Shaders</Button>}
      </div>
      {older.length > 0 && <details style={{ marginTop: 8 }}><summary>{older.length === 1 ? "1 earlier crash" : `${older.length} earlier crashes`}</summary><div className="stack">{older.map((c, i) => <div key={i}>{entry(c)}</div>)}</div></details>}
    </Note>
  );
}

function Output({ build }: { build: Build }) {
  const running = useApp((s) => !!runningFor(s, build.id));
  const [text, setText] = useState<string | null>();
  const [report, setReport] = useState<LogReport | null>();
  const [crashes, setCrashes] = useState<Crash[]>([]);
  const load = useCallback(() => {
    call<Crash[]>("crashes", { buildId: build.id }).then(setCrashes, () => setCrashes([]));
    void attempt("The output could not be read", () => call<string | null>("build_output", { buildId: build.id })).then((t) => setText(t ?? null));
    void attempt("The log could not be read", () => call<LogReport | null>("log_report", { buildId: build.id })).then((r) => setReport(r ?? null));
  }, [build.id]);
  useEffect(load, [load, running]);
  useEffect(() => {
    if (!running) return;
    const t = setInterval(() => void call<string | null>("build_output", { buildId: build.id }).then(setText, () => {}), 3000);
    return () => clearInterval(t);
  }, [running, build.id]);
  if (text === undefined || report === undefined) return <Loading>Reading logs</Loading>;
  return (
    <div className="output">
      {(crashes.length > 0 || (report && report.problems.length > 0)) && (
        <div className="problems stack">{crashes.length > 0 && <Crashes list={crashes} buildId={build.id} />}{report?.problems.map((p) => <Note key={p.title} tone="warn"><b>{p.title}</b>{p.count > 1 && <span className="dim"> {p.count} times</span>}<p>{p.advice}</p><code className="selectable dim" style={{ overflowWrap: "anywhere" }}>{p.line}</code></Note>)}</div>
      )}
      <div className="row between" style={{ flex: "none" }}>
        <p className="muted">{running ? "Printed since this start. Keeps up while the build runs." : text ? "Printed by the last start from VI Tweaks." : "Output shows up here after you start this build from VI Tweaks."}{report && !report.problems.length && " No known problems in its newest log."}</p>
        <div className="row"><Button small icon={RefreshCw} onClick={load}>Read again</Button>{build.paths.logs && <Button small icon={ScrollText} onClick={() => void attempt("Explorer could not open it", () => reveal("logs", build.id))}>Open logs</Button>}</div>
      </div>
      {text && <OutputLog text={text} />}
    </div>
  );
}

const HUD_METRICS: { key: keyof Omit<PerfHudOptions, "enabled" | "corner">; label: string }[] = [
  { key: "fps", label: "FPS" },
  { key: "fg_fps", label: "FG FPS" },
  { key: "frame_time_ms", label: "ms" },
  { key: "frames", label: "Frames" },
  { key: "low_1", label: "1% low" },
  { key: "vram", label: "VRAM" },
  { key: "gpu", label: "GPU %" },
  { key: "cpu", label: "CPU %" },
];

function PerfHudControls({ build, detail, includeCornerPanel = false }: { build: Build; detail: BuildDetail | null; includeCornerPanel?: boolean }) {
  const options = useApp((s) => launchFor(s.config, build.id));
  const running = useApp((s) => runningFor(s, build.id));
  const hud = options.perf_hud ?? DEFAULT_PERF_HUD;
  const saveLaunch = (patch: Partial<LaunchOptions>) =>
    void editConfig((c) => ({ ...c, launch: { ...c.launch, [build.id]: { ...launchFor(c, build.id), ...patch } } }));
  const saveHud = (patch: Partial<PerfHudOptions>) => saveLaunch({ perf_hud: { ...hud, ...patch } });
  const gameFps = running?.rendered_fps ?? running?.fps ?? null;
  const fgFps = running?.rendered_fps != null ? running.fps : null;
  return (
    <div className="stack" style={{ gap: 10 }}>
      {includeCornerPanel && detail?.can.perf_overlay && (
        <Setting title="Build performance panel (F9)" about="Starts the build's native D3D12 corner panel with FPS, (FG FPS), ms, and hardware usage. Toggle in-game with F9.">
          <Segments label="Build corner panel" value={options.perf_overlay} change={(perf_overlay) => saveLaunch({ perf_overlay })}
            choices={[{ value: "off", label: "Off" }, { value: "simple", label: "Simple" }, { value: "full", label: "Full" }]} />
        </Setting>
      )}
      <Setting title="Performance HUD overlay" about="Live transparent click-through overlay over the game window showing FPS, FG FPS, frame time (ms), total frames, and selected hardware counters. Updates live while playing.">
        <div className="row">
          <Select label="HUD corner" value={hud.corner} change={(v) => saveHud({ corner: v as PerfHudOptions["corner"] })}
            choices={[
              { value: "top-left", label: "Top left" },
              { value: "top-right", label: "Top right" },
              { value: "bottom-left", label: "Bottom left" },
              { value: "bottom-right", label: "Bottom right" },
            ]} />
          <Switch label="Live performance HUD" on={hud.enabled} change={(enabled) => saveHud({ enabled })} />
        </div>
      </Setting>
      <div className="setting" style={{ alignItems: "flex-start" }}>
        <div className="what">
          <h3>HUD counters</h3>
          <p>Choose which counters appear on screen when the live HUD is on.</p>
        </div>
        <div role="group" aria-label="Performance HUD metrics"
          style={{ display: "grid", gridTemplateColumns: "repeat(4, minmax(82px, auto))", gap: "8px 16px" }}>
          {HUD_METRICS.map((m) => (
            <label key={m.key} className="row" style={{ gap: 7, cursor: "pointer" }}>
              <input type="checkbox" className="check" checked={hud[m.key]} onChange={() => saveHud({ [m.key]: !hud[m.key] })} />
              <span className="muted">{m.label}</span>
            </label>
          ))}
        </div>
      </div>
      {running && (
        <div className="row small muted" style={{ flexWrap: "wrap", gap: 14, padding: "6px 12px", borderRadius: "var(--r-s)", background: "var(--bg-inset)", border: "1px solid var(--line)" }}>
          <span className="row" style={{ gap: 5 }}><Activity size={13} />Live:</span>
          <span>FPS <b className="num" style={{ color: "var(--text-strong)" }}>{fixed(gameFps, 1)}</b></span>
          <span>FG FPS <b className="num" style={{ color: "var(--text-strong)" }}>{fgFps != null ? fixed(fgFps, 1) : running.fps != null ? "off" : "–"}</b></span>
          <span>ms <b className="num" style={{ color: "var(--text-strong)" }}>{fixed(running.frame_time_ms, 1)}</b></span>
          <span>Frames <b className="num" style={{ color: "var(--text-strong)" }}>{running.total_frames != null ? running.total_frames.toLocaleString() : "–"}</b></span>
        </div>
      )}
    </div>
  );
}

function InstallViTweaksDialog({ open, close, onInstalled }: { open: boolean; close: () => void; onInstalled: (id: string | null, report: Report) => void }) {
  const [status, setStatus] = useState<ViTweaksBuildStatus | null>(null);
  const [loading, setLoading] = useState(false);
  const [fast, setFast] = useState(true);
  const [agility, setAgility] = useState(true);
  const [outcome, setOutcome] = useState<InstallOutcome | null>(null);
  const busy = useApp((s) => !!s.jobs["install-build"]);

  const refresh = useCallback(async () => {
    setLoading(true);
    const s = await attempt("Could not inspect setup prerequisites", () => call<ViTweaksBuildStatus>("vi_tweaks_build_status"));
    if (s) setStatus(s);
    setLoading(false);
  }, []);

  useEffect(() => {
    if (open) {
      setOutcome(null);
      void refresh();
    }
  }, [open, refresh]);

  const chooseDir = async () => {
    const picked = await attempt("Folder was not changed", () => call<string | null>("pick_vi_tweaks_build_folder"));
    if (picked && status) setStatus({ ...status, install_dir: picked });
  };

  const startInstall = async () => {
    const res = await runJob("install-build", "vi-tweaks build setup failed", () =>
      call<InstallOutcome>("install_vi_tweaks_build", { fast, installAgility: agility }),
    );
    if (!res) return;
    setOutcome(res);
    if (!res.cancelled) {
      onInstalled(res.build_id, res.report);
      toast("good", "vi-tweaks build is ready", `Installed in ${res.install_dir}`);
      close();
    }
  };

  const blocked = !status
    ? "Checking tools"
    : !status.online
      ? "Turn on Going online in Settings first"
      : status.mode === "source" && !status.can_build_from_source
        ? "Install the missing build tools listed below first"
        : false;

  return (
    <Dialog wide title="Download and set up vi-tweaks build" open={open} close={() => !busy && close()}
      foot={<>
        {!busy && <Button onClick={close}>Close</Button>}
        {!busy && <Button kind="primary" icon={Download} blocked={blocked} onClick={() => void startInstall()}>{status?.already_installed ? "Update / Reinstall" : "Download and set up"}</Button>}
      </>}>
      <div className="stack">
        <p className="muted">Downloads <code>Vertixx01/vi-tweaks-build</code> from GitHub, compiles/extracts the build and ported HLSL replacement shaders into your chosen folder, installs Direct3D 12 Agility SDK if needed, and selects it automatically.</p>
        {loading && !status ? <Loading>Checking GitHub and build tools</Loading> : status && (
          <>
            {!status.online && <Note tone="warn">Going online is turned off in Settings. Turn it on to download from GitHub.</Note>}
            {status.lookup_error && <Note tone="warn">GitHub check note: {status.lookup_error}</Note>}
            <Setting title="Source" about={status.mode === "release" ? `GitHub release ${status.release?.tag} (${status.release?.asset_name})` : `Builds directly from GitHub source (${status.repo}${status.head ? ` @ ${status.head.short_sha}` : ""}) because no prebuilt release zip is published yet.`}>
              <div className="row">
                <Tag tone="info">{status.mode === "release" ? `Release ${status.release?.tag}` : "GitHub source build"}</Tag>
                {status.release && <span className="dim small">{bytes(status.release.size)}</span>}
              </div>
            </Setting>
            <Setting title="Install folder" about={status.already_installed ? "An existing vi-tweaks-build.exe here will be updated cleanly while keeping your runtimes." : "Where vi-tweaks-build.exe and its shader-replace folder will be placed."}>
              <div className="row">
                <span className="mono small clip" style={{ maxWidth: 320 }} title={status.install_dir}>{status.install_dir}</span>
                <Button small icon={FolderOpen} blocked={busy && "Wait for setup to finish"} onClick={() => void chooseDir()}>Choose</Button>
              </div>
            </Setting>
            {status.mode === "source" && (
              <Setting title="Quick compile (-Fast)" about="Skips full link-time optimization so building from source finishes much sooner with negligible speed difference.">
                <Switch label="Quick compile" on={fast} change={setFast} disabled={busy} />
              </Setting>
            )}
            <Setting title="Set up Direct3D 12 runtime" about={status.has_agility ? "D3D12Core.dll is already present beside the build." : "Downloads Microsoft Direct3D 12 Agility SDK 1.620.2 (SHA-256 & Microsoft signature verified) into D3D12\\ so the build can start right away."}>
              <Switch label="Set up Direct3D 12 runtime" on={agility} change={setAgility} disabled={busy} />
            </Setting>
            {status.mode === "source" && (
              <details open={!status.can_build_from_source}>
                <summary className="small muted">Source build prerequisites ({status.tools.filter((t) => t.available).length} / {status.tools.length} ready)</summary>
                <div className="stack" style={{ gap: 6, marginTop: 8 }}>
                  {status.tools.map((t) => (
                    <div key={t.id} className="row between" style={{ gap: 8 }}>
                      <Tag tone={t.available ? "good" : "warn"}>{t.label}</Tag>
                      <span className="dim small mono clip" title={t.detail}>{t.detail}</span>
                    </div>
                  ))}
                </div>
              </details>
            )}
            <JobBar job="install-build" text={(done, total) => total ? `${bytes(done)} / ${bytes(total)}` : "Preparing"} />
            {outcome?.cancelled && <Note tone="info">Setup was stopped. {outcome.log_path && `Log saved at ${outcome.log_path}`}</Note>}
          </>
        )}
      </div>
    </Dialog>
  );
}

type Tab = "options" | "controls" | "starting" | "identity" | "output";

export function Builds() {
  const report = useApp((s) => s.report);
  const scanning = useApp((s) => s.scanning);
  const running = useApp((s) => s.live.running);
  const launch = useApp((s) => s.config.launch);
  const build = useBuild();
  const updates = useApp((s) => s.updates);
  const asked = useApp((s) => s.showOutput);
  const [tab, setTab] = useState<Tab>(asked ? "output" : "options");
  useEffect(() => { if (asked) { setTab("output"); set({ showOutput: false }); } }, [asked]);
  const [detail, setDetail] = useState<BuildDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = useCallback(() => {
    if (!build) return;
    setError(null);
    call<BuildDetail>("build_detail", { buildId: build.id }).then(setDetail, (e) => setError(String(e)));
  }, [build]);
  useEffect(() => { setDetail(null); load(); }, [build?.id]);
  useEffect(load, [launch, load]);
  const [installing, setInstalling] = useState(false);
  const add = async () => {
    const r = await attempt("That build was not added", () => call<Report | null>("add_build"));
    if (r) { set({ report: r }); chooseBuild(r.builds.at(-1)!.id); }
  };
  const tools = <>
    <Button icon={Download} kind="primary" onClick={() => setInstalling(true)}>Get vi-tweaks build</Button>
    <Button icon={Plus} onClick={() => void add()}>Add a build</Button>
    <Button icon={RefreshCw} busy={scanning} onClick={() => void scan()}>{scanning ? "Scanning" : "Scan"}</Button>
  </>;
  const installer = <InstallViTweaksDialog open={installing} close={() => setInstalling(false)} onInstalled={(id, next) => { set({ report: next }); if (id) chooseBuild(id); void checkUpdates(true); }} />;
  if (!report.builds.length) {
    return <><Head title="Builds" /><Empty title={scanning ? "Looking for builds" : "No builds found"} actions={tools}>{scanning ? "This reads a few well-known folders and the ones you added. It takes a few seconds." : "Download and set up vi-tweaks build automatically from GitHub, point VI Tweaks at a build's program, or add a search folder in Settings."}</Empty>{installer}</>;
  }
  return (
    <>
      {installer}
      <Head title="Builds" actions={tools}>{report.builds.length === 1 ? "1 build" : `${report.builds.length} builds`} on this PC. The one you pick here is used on every page.</Head>
      <div className="page-body flush">
        <div role="list" aria-label="Builds" style={{ width: 272, flex: "none", overflowY: "auto", borderRight: "1px solid var(--line)" }}>
          {report.builds.map((b) => (
            <RightClick key={b.id} items={[
              ...consoles.map((c) => ({ label: `Start as ${c.label}`, icon: Play, blocked: !!running.length || b.launch === "none", run: () => { chooseBuild(b.id); void startBuild(b, c.value); } })),
              "-",
              { label: "Show in Explorer", icon: FolderOpen, run: () => void attempt("Explorer could not open it", () => reveal("build", b.id)) },
              { label: "Copy path", icon: Copy, run: () => void copy(b.exe_path) },
            ]}>
              <button className="list-row" style={{ paddingLeft: 18, paddingRight: 14 }} aria-pressed={b.id === build?.id} onClick={() => chooseBuild(b.id)}>
                <div className="grow">
                  <div className="row between"><b className="clip">{b.name}</b>{running.some((r) => r.build_id === b.id) && <Tag tone="good">Running</Tag>}</div>
                  <div className="dim small clip">{[b.version, updates?.builds.some((u) => u.build_id === b.id && u.newer) && "newer version out", b.confidence === "low" && "unsure"].filter(Boolean).join(", ") || "Version not stated"}</div>
                </div>
              </button>
            </RightClick>
          ))}
        </div>
        {build ? (
          <div className="grow" style={{ display: "flex", flexDirection: "column", minHeight: 0 }}>
            <div className="row" style={{ padding: "14px 24px 12px", borderBottom: "1px solid var(--line)" }}>
              <div className="grow" style={{ minWidth: 0 }}>
                <div className="row"><h2 className="plain clip" title={build.name} style={{ fontSize: 15, minWidth: 0 }}>{build.name}</h2><Tag tone={sureness[build.confidence].tone} tip={sureness[build.confidence].tip}>{sureness[build.confidence].text}</Tag></div>
                <p className="dim small clip">{build.family_name}{build.version && ` ${build.version}`}{build.note && `. ${build.note}`}</p>
              </div>
              <Segments label="Section" value={tab} change={setTab} choices={[{ value: "options", label: "Options" }, { value: "controls", label: "Controls" }, { value: "starting", label: "Starting" }, { value: "identity", label: "Identity" }, { value: "output", label: "Output" }]} />
              <Menu items={[
                { label: "Show in Explorer", icon: FolderOpen, run: () => void attempt("Explorer could not open it", () => reveal("build", build.id)) },
                { label: "Copy path", icon: Copy, run: () => void copy(build.exe_path) },
                { label: "Check for newer versions", icon: RefreshCw, run: () => void checkUpdates(true) },
                !!build.repo && { label: "Open the project page", run: () => void openUrl(`https://github.com/${build.repo}`) },
              ]}><Button kind="quiet" icon={Ellipsis} aria-label="More" /></Menu>
            </div>
            <NewVersion build={build} />
            {startBlocked(build) && !running.length && <div style={{ padding: "12px 24px 0" }}><Note tone="warn">{startBlocked(build)}.</Note></div>}
            {error ? <Empty title="This build's options could not be read" actions={<Button onClick={load}>Try again</Button>}>{error}</Empty> : !detail ? <Loading>Reading the build</Loading> :
              tab === "options" ? (
                <div className="grow" style={{ display: "flex", flexDirection: "column", minHeight: 0 }}>
                  {(build.family === "vi-tweaks-build" || detail.can.perf_overlay) && (
                    <section className="section" style={{ padding: "12px 24px", borderBottom: "1px solid var(--line)", flex: "none" }}>
                      <h3 style={{ marginBottom: 6 }}>Performance display</h3>
                      <PerfHudControls build={build} detail={detail} includeCornerPanel />
                    </section>
                  )}
                  <Options key={build.id} build={build} detail={detail} reload={load} />
                </div>
              ) : tab === "controls" ? <Controls key={build.id} build={build} /> : tab === "starting" ? <Starting build={build} detail={detail} /> :
              tab === "identity" ? <Identity build={build} /> : <Output build={build} />}
          </div>
        ) : <Empty title="Choose a build">Pick one on the left to see its options.</Empty>}
      </div>
    </>
  );
}
