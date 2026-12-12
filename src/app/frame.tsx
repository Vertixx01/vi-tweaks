/** The window around every page: title bar, navigation and the strip with live readings. */
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Bell, Check, ChevronDown, Circle, Copy, Menu, Minus, Play, Search, Square, X } from "lucide-react";
import { DropdownMenu as DM, Popover } from "radix-ui";
import { useEffect, useState } from "react";
import { consoleName, consoles, startBlocked, startBuild, stopBuild, stopRecording } from "@/lib/actions";
import { inApp, on } from "@/lib/api";
import { ago, duration, fixed, gb, known } from "@/lib/format";
import { editConfig, go, launchFor, runningFor, set, useApp, useBuild } from "@/lib/store";
import type { LaunchOptions, Sourced } from "@/lib/types";
import { Button, IconButton, Tip } from "@/ui";
import { Trace } from "@/ui/charts";
import { version } from "../../package.json";
import { PAGES } from "./pages";

const Mark = () => (
  <svg viewBox="0 0 20 20" aria-hidden fill="none" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round">
    <path d="M2 4l5.2 12L12.4 4" stroke="var(--text)" /><path d="M17 4v12" stroke="var(--accent)" />
  </svg>
);

export function chooseBuild(id: string) {
  void editConfig((c) => ({ ...c, active_build_id: id }));
}

function BuildSwitch() {
  const builds = useApp((s) => s.report.builds);
  const running = useApp((s) => s.live.running);
  const build = useBuild();
  if (!builds.length) return <button className="build-switch" onClick={() => go("builds")}><span>No builds found yet</span></button>;
  return (
    <DM.Root>
      <DM.Trigger className="build-switch" aria-label="Build in use">
        <b className="clip">{build?.name ?? "Choose a build"}</b>{build?.version && <span>{build.version}</span>}<ChevronDown size={14} />
      </DM.Trigger>
      <DM.Portal>
        <DM.Content className="menu" align="start" sideOffset={4} style={{ minWidth: 300 }}>
          <DM.RadioGroup value={build?.id} onValueChange={chooseBuild}>
            {builds.map((b) => (
              <DM.RadioItem key={b.id} value={b.id} className="menu-item">
                <span className="grow clip">{b.name}</span>
                <span className="dim small">{running.some((r) => r.build_id === b.id) ? "running" : b.version}</span>
                <DM.ItemIndicator><Check /></DM.ItemIndicator>
              </DM.RadioItem>
            ))}
          </DM.RadioGroup>
        </DM.Content>
      </DM.Portal>
    </DM.Root>
  );
}

function Notifications() {
  const log = useApp((s) => s.log);
  const unread = useApp((s) => s.unread);
  return (
    <Popover.Root onOpenChange={(o) => o && set({ unread: 0 })}>
      <Tip text="Messages">
        <Popover.Trigger asChild>
          <button className="btn quiet icon" aria-label={unread ? `Messages, ${unread} new` : "Messages"} style={unread ? { color: "var(--accent)" } : undefined}><Bell /></button>
        </Popover.Trigger>
      </Tip>
      <Popover.Portal>
        <Popover.Content className="menu" align="end" sideOffset={4} style={{ width: 360, padding: 0 }}>
          {log.length ? log.map((t) => (
            <div key={t.id} style={{ padding: "10px 14px", borderBottom: "1px solid var(--line)" }}>
              <div className="row between"><b>{t.title}</b><span className="dim small">{ago(t.at)}</span></div>
              {t.body && <p className="muted small selectable" style={{ overflowWrap: "anywhere" }}>{t.body}</p>}
            </div>
          )) : <p className="muted" style={{ padding: 16 }}>Nothing yet. Results and problems from this session show up here.</p>}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

function WindowButtons() {
  const [max, setMax] = useState(false);
  // Windows itself handles the mouse here, for its Snap Layouts, so it also reports the hover.
  const [over, setOver] = useState(false);
  useEffect(() => {
    if (!inApp) return;
    const w = getCurrentWindow();
    const read = () => void w.isMaximized().then(setMax);
    read();
    const off = [w.onResized(read), on<boolean>("maximise-hover", setOver)];
    return () => off.forEach((o) => void o.then((f) => f()));
  }, []);
  const act = (f: (w: ReturnType<typeof getCurrentWindow>) => void) => () => inApp && f(getCurrentWindow());
  return (
    <div className="window-buttons">
      <button aria-label="Minimise" onClick={act((w) => void w.minimize())}><Minus size={15} strokeWidth={1.4} /></button>
      <button aria-label={max ? "Restore" : "Maximise"} className={over ? "over" : undefined} onClick={act((w) => void w.toggleMaximize())}>
        {max ? <Copy size={13} strokeWidth={1.4} style={{ transform: "scaleX(-1)" }} /> : <Square size={12} strokeWidth={1.4} />}
      </button>
      <button aria-label="Close" className="close" onClick={act((w) => void w.close())}><X size={16} strokeWidth={1.4} /></button>
    </div>
  );
}

export function TitleBar({ search }: { search: () => void }) {
  const page = useApp((s) => s.page);
  const name = PAGES.flat().find((p) => p.id === page)?.name;
  return (
    <header className="titlebar" data-tauri-drag-region>
      <BuildSwitch />
      {!inApp && <span className="tag accent">Sample data, not a real PC</span>}
      <div className="grow" data-tauri-drag-region />
      <div className="title" aria-hidden><Mark /><b>VI Tweaks</b>{name && <span>- {name}</span>}</div>
      <IconButton label="Search (Ctrl K)" icon={Search} onClick={search} />
      <Notifications />
      <WindowButtons />
    </header>
  );
}

/** Names for the groups in PAGES, in the same order. */
const GROUPS = ["General", "Look", "Tune", "Library", "More"];

export function Sidebar() {
  const page = useApp((s) => s.page);
  const compact = useApp((s) => s.config.appearance.compact_sidebar);
  return (
    <nav className="sidebar" aria-label="Sections">
      <div className="side-head">
        <div className="brand"><span className="logo"><Mark /></span><span><b>VI Tweaks</b><small>v{version}</small></span></div>
        <IconButton label={compact ? "Widen the sidebar" : "Narrow the sidebar"} icon={Menu}
          onClick={() => void editConfig((c) => ({ ...c, appearance: { ...c.appearance, compact_sidebar: !compact } }))} />
      </div>
      {PAGES.map((group, i) => (
        <div key={i} style={{ display: "contents" }}>
          {i === PAGES.length - 1 && <div className="grow" />}
          <div className="group-label" aria-hidden><span>{GROUPS[i]}</span></div>
          {group.map(({ id, name, icon: Icon }) => {
            const item = <button className="nav" aria-current={page === id ? "page" : undefined} aria-label={name} onClick={() => go(id)}><Icon aria-hidden /><span>{name}</span></button>;
            return compact ? <Tip key={id} text={name}>{item}</Tip> : <div key={id}>{item}</div>;
          })}
        </div>
      ))}
    </nav>
  );
}

function Small({ name, value, unit, digits = 0 }: { name: string; value?: Sourced<number>; unit: string; digits?: number }) {
  const body = <div className="reading" tabIndex={value?.state === "unavailable" ? 0 : undefined}>{name}<b className="num">{value?.state === "known" ? `${value.value.toFixed(digits)}${unit}` : "–"}</b></div>;
  return value?.state === "unavailable" ? <Tip text={value.reason}>{body}</Tip> : body;
}

export function Strip() {
  const build = useBuild();
  const run = useApp((s) => runningFor(s, s.config.active_build_id) ?? s.live.running[0] ?? null);
  const recording = useApp((s) => s.live.recording);
  const sensors = useApp((s) => s.sensors);
  const trace = useApp((s) => s.trace);
  // Re-read when the game folder changes, because that decides whether starting is possible.
  useApp((s) => s.config.game_dir);
  const [busy, setBusy] = useState(false);
  const [used, total] = [known(sensors?.vram_used_mb), known(sensors?.vram_total_mb)];
  const blocked = startBlocked(build);
  const console = useApp((s) => (build && build.launch !== "none" ? launchFor(s.config, build.id).console : null));
  const start = async (as?: LaunchOptions["console"]) => { setBusy(true); await startBuild(undefined, as); setBusy(false); };
  return (
    <footer className="strip" aria-label="Live readings">
      {run ? (
        <div className="state"><b style={{ color: "var(--text)" }}>{run.build_name}</b> <span className="num">running {duration(run.uptime_s)}</span></div>
      ) : <div className="state">{build ? `${build.name} is not running` : "No build chosen"}</div>}
      {run && (
        <>
          <div className="reading">
            <b className="num">{run.rendered_fps ? `${fixed(run.rendered_fps)} (${fixed(run.fps)})` : fixed(run.fps)}</b> fps
          </div>
          {run.frame_time_ms != null && <div className="reading"><b className="num">{run.frame_time_ms.toFixed(1)}</b> ms</div>}
          {run.total_frames != null && <div className="reading">frames<b className="num">{run.total_frames.toLocaleString()}</b></div>}
        </>
      )}
      <Trace frames={trace} />
      <Small name="GPU" value={sensors?.gpu_load} unit="%" />
      <Small name="" value={sensors?.gpu_temp} unit=" °C" />
      <div className="reading">VRAM<b className="num">{used !== null && total !== null ? `${(used / 1024).toFixed(1)} / ${gb(total)}` : "–"}</b></div>
      <Small name="CPU" value={sensors?.cpu_load} unit="%" />
      {recording && (
        <Button small icon={Circle} onClick={() => void stopRecording()} style={{ color: "var(--bad)" }}>
          <span className="num">Stop recording {duration(recording.seconds)}</span>
        </Button>
      )}
      {run ? <Button icon={Square} onClick={() => void stopBuild(run.pid, run.build_name, run.ours)}>Stop</Button> : (
        <div className="joined">
          <Button kind="primary" icon={Play} busy={busy} blocked={blocked} onClick={() => void start()}>{console ? `Start as ${consoleName(console)}` : "Start"}</Button>
          {!blocked && (
            <DM.Root>
              <DM.Trigger asChild><Button kind="primary" icon={ChevronDown} aria-label="Choose the console to start as" /></DM.Trigger>
              <DM.Portal>
                <DM.Content className="menu" align="end" side="top" sideOffset={6} collisionPadding={8}>
                  {consoles.map((c) => (
                    <DM.Item key={c.value} className="menu-item" onSelect={() => void start(c.value)}>
                      <Play aria-hidden /><span className="grow"><b>Start as {c.label}</b><span className="dim small" style={{ display: "block" }}>{c.about}</span></span>
                      {c.value === console && <Check aria-label="Used last" />}
                    </DM.Item>
                  ))}
                </DM.Content>
              </DM.Portal>
            </DM.Root>
          )}
        </div>
      )}
    </footer>
  );
}
