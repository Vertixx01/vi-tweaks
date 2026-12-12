import { useSyncExternalStore } from "react";
import { call, on } from "./api";
import { exitText } from "./log";
import type {
  Build, Community, Config, Hardware, JobEvent, LaunchOptions, Live, Look, PerfHudOptions, Plan, Report, RunningBuild, Sensors, Start, Updates,
} from "./types";

export type Page =
  | "overview" | "builds" | "community" | "picture" | "hdr" | "optimize" | "upscaling" | "shaders" | "performance" | "saves" | "mods"
  | "history" | "settings";

export interface Toast { id: number; tone: "good" | "bad" | "info"; title: string; body?: string; at: number; action?: { label: string; run: () => void } }
export interface Ask {
  title: string;
  body: React.ReactNode;
  action: string;
  danger?: boolean;
  resolve: (yes: boolean) => void;
}

interface State {
  ready: boolean;
  failed: string | null;
  version: string;
  page: Page;
  config: Config;
  report: Report;
  families: Start["families"];
  neutral: Look;
  hardware: Hardware | null;
  sensors: Sensors | null;
  live: Live;
  /** Recent frame times of the running build, for the strip. */
  trace: number[];
  scanning: boolean;
  community: Community | null;
  updates: Updates | null;
  communityBusy: boolean;
  jobs: Record<string, JobEvent>;
  toasts: Toast[];
  log: Toast[];
  unread: number;
  ask: Ask | null;
  /** Text another page asked the options list to show. */
  find: string;
  /** Asks the Builds page to open on the output. */
  showOutput: boolean;
  /** Set when a recording is saved, so the Performance page can open it. */
  lastRecording: number | null;
  plan: { plan: Plan; note?: React.ReactNode; done?: [title: string, body?: string]; resolve: (done: boolean) => void } | null;
}

let state = {
  ready: false, failed: null, version: "", page: "overview", families: [], hardware: null, sensors: null,
  live: { running: [], recording: null }, trace: [], scanning: false, community: null, updates: null, communityBusy: false, jobs: {}, toasts: [],
  log: [], unread: 0, find: "", showOutput: false, lastRecording: null, ask: null, plan: null, report: { games: [], builds: [], scanned_roots: [], missing_roots: [] },
} as unknown as State;

const listeners = new Set<() => void>();
export const get = () => state;
export function set(patch: Partial<State>) {
  state = { ...state, ...patch };
  listeners.forEach((l) => l());
}
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => void listeners.delete(l);
};
/** Re-renders only when the selected value changes, so select stored values rather than building new ones. */
export function useApp<T>(select: (s: State) => T): T {
  return useSyncExternalStore(subscribe, () => select(state));
}

let nextId = 1;
export function toast(tone: Toast["tone"], title: string, body?: string, action?: Toast["action"]) {
  const t: Toast = { id: nextId++, tone, title, body, action, at: Date.now() };
  set({ toasts: [...state.toasts, t].slice(-4), log: [t, ...state.log].slice(0, 50), unread: state.unread + 1 });
  setTimeout(() => dismiss(t.id), tone === "bad" ? 12000 : action ? 9000 : 5000);
}
export const dismiss = (id: number) => set({ toasts: state.toasts.filter((t) => t.id !== id) });

/** Runs something and reports a failure. Returns undefined when it failed. */
export async function attempt<T>(what: string, run: () => Promise<T>): Promise<T | undefined> {
  try {
    return await run();
  } catch (e) {
    toast("bad", what, String(e));
    return undefined;
  }
}

export const confirm = (a: Omit<Ask, "resolve">) => new Promise<boolean>((resolve) => set({ ask: { ...a, resolve } }));

/** Shows exactly which files would change, and applies the plan only on a yes. */
export function review(plan: Plan, note?: React.ReactNode, done?: [title: string, body?: string]): Promise<boolean> {
  if (plan.files.every((f) => f.action === "unchanged")) {
    void call("drop_plan", { token: plan.token });
    toast("info", "Nothing to change", "The files already have this content.");
    return Promise.resolve(false);
  }
  return new Promise((resolve) => set({ plan: { plan, note, done, resolve } }));
}

export const go = (page: Page) => set({ page });

export const activeBuild = (s: State): Build | null => s.report.builds.find((b) => b.id === s.config?.active_build_id) ?? null;
export const useBuild = () => useApp(activeBuild);
export const runningFor = (s: State, id?: string | null): RunningBuild | null => s.live.running.find((r) => r.build_id === id) ?? null;
export const DEFAULT_PERF_HUD: PerfHudOptions = {
  enabled: false,
  corner: "top-left",
  fps: true,
  fg_fps: true,
  frame_time_ms: true,
  frames: true,
  low_1: false,
  vram: false,
  gpu: false,
  cpu: false,
};
const DEFAULT_LAUNCH_OPTIONS: LaunchOptions = {
  console: "series-x",
  skip_intro: true,
  stream_budget_mb: null,
  borderless: false,
  screen: null,
  use_hook: false,
  perf_overlay: "off",
  perf_hud: DEFAULT_PERF_HUD,
};
export const launchFor = (c: Config, id: string): LaunchOptions => c.launch[id] ?? DEFAULT_LAUNCH_OPTIONS;
export const lookFor = (c: Config, id?: string | null): Look => (id && c.looks[id]) || c.default_look;

let saving: Promise<unknown> = Promise.resolve();
/** Applies an edit at once and saves it. Saves run one after another, so a slow one cannot undo a later one. */
export function editConfig(edit: (c: Config) => Config) {
  const next = edit(state.config);
  set({ config: next });
  saving = saving.then(async () => {
    const saved = await attempt("Settings were not saved", () => call<Config>("save_config", { config: state.config }));
    if (saved === undefined) return;
    set({ config: { ...state.config, search_roots: saved.search_roots, game_dir: saved.game_dir } });
  });
  return saving;
}

export async function scan() {
  if (state.scanning) return;
  set({ scanning: true });
  const report = await attempt("The scan did not finish", () => call<Report>("scan"));
  if (report) {
    const fresh = await call<Start>("start");
    set({ report, config: fresh.config });
  }
  set({ scanning: false });
}

export async function loadCommunity(refresh: boolean) {
  if (state.communityBusy) return;
  set({ communityBusy: true });
  const community = await attempt("Community data could not be read", () => call<Community>("community", { refresh }));
  set({ community: community ?? state.community, communityBusy: false });
}

/** Looks for newer releases of the builds here. Without `refresh` it asks GitHub at most once a day. */
export async function checkUpdates(refresh: boolean) {
  const updates = await call<Updates>("updates", { refresh }).catch((e) => { if (refresh) toast("bad", "Newer versions could not be checked", String(e)); return null; });
  if (!updates) return;
  set({ updates });
  if (!refresh) return;
  const n = updates.builds.filter((u) => u.newer).length;
  if (updates.problem) toast("bad", "Not every project could be checked", updates.problem);
  else toast("info", n ? `${n === 1 ? "1 build has" : `${n} builds have`} a newer version` : "No newer versions found", "VI Tweaks never downloads one for you.");
}

export async function begin() {
  try {
    const s = await call<Start>("start");
    set({ ready: true, version: s.version, config: s.config, report: s.report, families: s.families, neutral: s.neutral_look });
    s.notices.forEach((n) => toast("info", "Since last time", n));
  } catch (e) {
    set({ failed: String(e) });
    return;
  }
  void on<Sensors>("sensors", (sensors) => set({ sensors }));
  void on<Live>("live", (live) => {
    const first = live.running[0];
    set({ live, trace: first ? [...state.trace, ...first.frames].slice(-360) : state.trace.length ? [] : state.trace });
  });
  void on<JobEvent>("job", (j) => set({ jobs: { ...state.jobs, [j.job]: j } }));
  void on<{ build_name: string; code: number | null; ours: boolean; seconds: number }>("build-ended", (e) => {
    // Its first run makes files VI Tweaks could not have seen before.
    void call<Start>("start").then((s) => set({ report: s.report }), () => {});
    if (e.ours && e.code) {
      toast("bad", `${e.build_name} stopped: ${exitText(e.code)}`, e.seconds < 20 ? "It closed soon after starting. Its output may say why." : undefined, {
        label: "Show its output", run: () => { set({ showOutput: true }); go("builds"); },
      });
    } else toast("info", `${e.build_name} closed`);
  });
  void on<{ title: string; body: string }>("notice", (e) => toast("info", e.title, e.body));
  void on<{ id: number | null; error: string | null }>("recording-saved", (e) => {
    if (e.error) toast("bad", "The recording was not saved", e.error);
    else if (e.id) { set({ lastRecording: e.id }); toast("good", "Recording saved", undefined, { label: "Show", run: () => go("performance") }); }
    else toast("info", "The recording was too short to keep");
  });
  void attempt("Your hardware could not be read", () => call<Hardware>("hardware", { refresh: false })).then((h) => h && set({ hardware: h }));
  if (!state.report.builds.length) void scan();
  void checkUpdates(false);
  await loadCommunity(false);
  const checked = state.community?.builds?.checked_at;
  const stale = !checked || Date.now() - Date.parse(checked) > 6 * 3600_000;
  if (state.config.online && stale) void loadCommunity(true);
}

export function finishJob(job: string) {
  const { [job]: _, ...jobs } = state.jobs;
  set({ jobs });
}
