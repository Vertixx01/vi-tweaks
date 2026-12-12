/** Editing the look of the chosen build: try it live, save it, step back and forward. */
import { useCallback, useEffect, useRef, useState } from "react";
import { call } from "./api";
import { attempt, get, lookFor, runningFor, set, useApp, useBuild } from "./store";
import type { BuildDetail, Config, Look } from "./types";

type Steps = { past: Look[]; future: Look[] };
const steps = new Map<string, Steps>();
const stepsOf = (id: string) => {
  if (!steps.has(id)) steps.set(id, { past: [], future: [] });
  return steps.get(id)!;
};
export const same = (a: Look, b: Look) => (Object.keys(a) as (keyof Look)[]).every((k) => a[k] === b[k]);

let sending = 0;
let next: { buildId: string | null; look: Look; compare: number } | null = null;
/** At most one message per drawn frame, always the newest. */
function send(buildId: string | null, look: Look, compare: number) {
  next = { buildId, look, compare };
  if (sending) return;
  sending = requestAnimationFrame(() => {
    sending = 0;
    if (next) void call("try_look", next).catch(() => {});
  });
}

let saving: Promise<unknown> = Promise.resolve();
function save(buildId: string | null, look: Look | null) {
  saving = saving.then(async () => {
    const c = await attempt("The look was not saved", () => call<Config>("save_look", { buildId, look }));
    if (c) set({ config: { ...get().config, looks: c.looks, default_look: c.default_look } });
  });
  return saving;
}

export function useLook(compare = 0) {
  const build = useBuild();
  const id = build?.id ?? null;
  const key = id ?? "";
  const saved = useApp((s) => lookFor(s.config, id));
  const own = useApp((s) => !!id && !!s.config.looks[id]);
  const [draft, setDraft] = useState<{ key: string; look: Look } | null>(null);
  const look = draft?.key === key ? draft.look : saved;
  const now = useRef(look);
  now.current = look;

  const tryOut = useCallback((patch: Partial<Look>) => {
    now.current = { ...now.current, ...patch };
    setDraft({ key, look: now.current });
    send(id, now.current, compare);
  }, [key, id, compare]);

  const put = useCallback(async (to: Look) => {
    now.current = to;
    setDraft({ key, look: to });
    send(id, to, compare);
    await save(id, to);
    setDraft((d) => (d?.look === to ? null : d));
  }, [key, id, compare]);

  const commit = useCallback(() => {
    const before = lookFor(get().config, id);
    if (same(before, now.current)) return;
    const s = stepsOf(key);
    s.past = [...s.past, before].slice(-60);
    s.future = [];
    void put(now.current);
  }, [key, id, put]);

  const step = (from: "past" | "future") => {
    const s = stepsOf(key);
    const to = s[from].at(-1);
    if (!to) return;
    const other = from === "past" ? "future" : "past";
    s[from] = s[from].slice(0, -1);
    s[other] = [...s[other], now.current];
    void put(to);
  };

  // The split follows along in the game, and is gone from it when the page closes.
  useEffect(() => { if (runningFor(get(), id)) send(id, now.current, compare); }, [id, compare]);
  useEffect(() => () => { if (runningFor(get(), id)) send(id, lookFor(get().config, id), 0); }, [id]);

  return {
    build, look, own, tryOut, commit,
    apply: (to: Partial<Look>) => { tryOut(to); commit(); },
    undo: () => step("past"), redo: () => step("future"),
    canUndo: !!steps.get(key)?.past.length, canRedo: !!steps.get(key)?.future.length,
    forget: () => { setDraft(null); void save(id, null); },
    share: () => save(null, now.current),
  };
}

/** What the chosen build can do. Null while it is being read. A new `version` reads it again. */
export function useDetail(version = 0): BuildDetail | null {
  const build = useBuild();
  const launch = useApp((s) => s.config.launch);
  const [found, setFound] = useState<{ id: string; detail: BuildDetail } | null>(null);
  useEffect(() => {
    if (!build) return;
    let current = true;
    call<BuildDetail>("build_detail", { buildId: build.id }).then((detail) => { if (current) setFound({ id: build.id, detail }); }, () => {});
    return () => void (current = false);
  }, [build, launch, version]);
  return found && found.id === build?.id ? found.detail : null;
}
