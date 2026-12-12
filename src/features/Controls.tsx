/** Keys and mouse settings of one build. Keys are set by pressing them. */
import { Plus, RotateCcw, X } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { call } from "@/lib/api";
import { keyName, keyText, mouseName } from "@/lib/keys";
import { attempt, review, runningFor, toast, useApp } from "@/lib/store";
import type { Build, ControlAction, Controls as View, Plan } from "@/lib/types";
import { Button, Empty, IconButton, Loading, Note, SearchBox, Select, Setting, Switch, Tag } from "@/ui";

/** Waits for one key, mouse button or wheel turn, and keeps it away from the rest of the window. */
function useRecorder(accepted: string[], done: (id: string, key: string) => void) {
  const [id, setId] = useState<string | null>(null);
  const finish = useRef(done);
  finish.current = done;
  useEffect(() => {
    if (!id) return;
    const take = (e: Event) => { e.preventDefault(); e.stopPropagation(); };
    const give = (name: string | null | undefined) => {
      const key = name && accepted.find((a) => a.toLowerCase() === name.toLowerCase());
      if (key) finish.current(id, key);
      else toast("bad", "This build cannot use that key");
      setId(null);
    };
    const own = (e: Event) => e.target instanceof Element && !!e.target.closest("[data-recording]");
    const key = (e: KeyboardEvent) => { take(e); if (!e.repeat) give(keyName(e.keyCode, accepted)); };
    const mouse = (e: MouseEvent) => { if (own(e)) return; take(e); give(mouseName(e.button)); };
    const wheel = (e: WheelEvent) => { take(e); if (e.deltaY) give(e.deltaY < 0 ? "WheelUp" : "WheelDown"); };
    const stop = () => setId(null);
    const opts = { capture: true, passive: false };
    window.addEventListener("keydown", key, opts);
    window.addEventListener("mousedown", mouse, opts);
    window.addEventListener("wheel", wheel, opts);
    window.addEventListener("blur", stop);
    const t = setTimeout(stop, 8000);
    return () => {
      clearTimeout(t);
      window.removeEventListener("keydown", key, opts);
      window.removeEventListener("mousedown", mouse, opts);
      window.removeEventListener("wheel", wheel, opts);
      window.removeEventListener("blur", stop);
      // The press that was just used also sends these. None of them may reach a button or go back a page.
      const rest = ["keyup", "mouseup", "click", "auxclick", "contextmenu"] as const;
      rest.forEach((n) => window.addEventListener(n, take, opts));
      setTimeout(() => rest.forEach((n) => window.removeEventListener(n, take, opts)), 250);
    };
  }, [id, accepted]);
  return { id, start: setId };
}

const same = (a: string[] | null, b: string[] | null) => (a ?? ["?"]).join().toLowerCase() === (b ?? ["?"]).join().toLowerCase();
const listed = (text: string | null) => (text === null ? null : text === "none" ? [] : text.split(",").map((k) => k.trim()));

export function Controls({ build }: { build: Build }) {
  const running = useApp((s) => !!runningFor(s, build.id));
  const [view, setView] = useState<View | null>();
  const [error, setError] = useState<string | null>(null);
  const [keys, setKeys] = useState<Record<string, string[]>>({});
  const [values, setValues] = useState<Record<string, string>>({});
  const [find, setFind] = useState("");
  const load = useCallback(() => {
    setError(null);
    call<View | null>("controls", { buildId: build.id }).then(setView, (e) => setError(String(e)));
  }, [build.id]);
  useEffect(load, [load]);

  const now = useCallback((a: ControlAction) => keys[a.id] ?? a.keys, [keys]);
  const put = (a: ControlAction, next: string[]) => setKeys((k) => ({ ...k, [a.id]: next }));
  const accepted = useMemo(() => view?.accepted ?? [], [view]);
  const recorder = useRecorder(accepted, (id, key) => {
    const a = view?.actions.find((x) => x.id === id);
    if (!a) return;
    const had = now(a) ?? [];
    put(a, a.single ? [key] : had.some((k) => k.toLowerCase() === key.toLowerCase()) ? had : [...had, key]);
  });
  const users = useMemo(() => {
    const out = new Map<string, ControlAction[]>();
    for (const a of view?.actions ?? []) for (const k of now(a) ?? []) out.set(k.toLowerCase(), [...(out.get(k.toLowerCase()) ?? []), a]);
    return out;
  }, [view, now]);

  if (error) return <Empty title="This build's keys could not be read" actions={<Button onClick={load}>Try again</Button>}>{error}</Empty>;
  if (view === undefined) return <Loading>Reading the keys</Loading>;
  if (!view) return <Empty title="Keys are set in the build itself">VI Tweaks does not know how this build stores its keys. Most builds have a Controls page in their own menu (F10 or F1 while playing).</Empty>;

  const changedKeys = view.actions.filter((a) => a.id in keys && !same(keys[a.id], a.keys));
  const changedValues = view.options.filter((o) => o.id in values && values[o.id] !== (o.value ?? ""));
  const wrong = changedValues.find((o) => o.range && !(Number(values[o.id]) >= o.range[0] && Number(values[o.id]) <= o.range[1]));
  const n = changedKeys.length + changedValues.length;
  const clear = () => { setKeys({}); setValues({}); };
  const save = async () => {
    const changes = [...changedValues.map((o) => ({ id: o.id, value: values[o.id] })), ...changedKeys.map((a) => ({ id: a.id, value: keys[a.id].join(", ") || "none" }))];
    const plan = await attempt("The changes were not prepared", () => call<Plan>("plan_controls", { buildId: build.id, changes }));
    if (plan && (await review(plan))) { clear(); load(); }
  };
  const resettable = view.actions.filter((a) => a.default !== null && !same(now(a), listed(a.default)));
  const set = view.has_sets ? values.profile ?? view.options.find((o) => o.id === "profile")?.value : null;
  const words = find.toLowerCase().split(/\s+/).filter(Boolean);
  const shown = view.actions.filter((a) => words.every((w) => `${a.label} ${a.about} ${a.group} ${(now(a) ?? []).map(keyText).join(" ")}`.toLowerCase().includes(w)));
  const groups = [...new Set(shown.map((a) => a.group))];

  const row = (a: ControlAction) => {
    const list = now(a);
    const also = [...new Set((list ?? []).flatMap((k) => users.get(k.toLowerCase()) ?? []))].filter((x) => x.id !== a.id);
    const recording = recorder.id === a.id;
    return (
      <Setting key={a.id} title={a.label} about={<>{a.about}{also.length > 0 && <span className="dim"> Shares a key with {also.map((x) => x.label).join(", ")}.</span>}</>}>
        <div className="row keys">
          {list === null ? <span className="dim small">The build decides</span> : !list.length && !recording && <span className="dim small">No key</span>}
          {list?.map((k) => (
            <span key={k} className={`key${same(list, a.keys) ? "" : " changed"}`}>{keyText(k)}
              <button type="button" aria-label={`Remove ${keyText(k)} from ${a.label}`} onClick={() => put(a, list.filter((x) => x !== k))}><X aria-hidden /></button>
            </span>
          ))}
          {recording ? <Button small kind="primary" data-recording onClick={() => recorder.start(null)}>Press a key, or click here to stop</Button>
            : <Button small icon={a.single && list?.length ? undefined : Plus} aria-label={`Set a key for ${a.label}`} blocked={view.blocked} onClick={() => recorder.start(a.id)}>{a.single && list?.length ? "Change" : "Add"}</Button>}
          {a.default !== null && !same(list, listed(a.default)) && <IconButton small label={`Back to default (${listed(a.default)!.map(keyText).join(", ") || "no key"})`} icon={RotateCcw} onClick={() => put(a, listed(a.default)!)} />}
        </div>
      </Setting>
    );
  };
  return (
    <>
      <div className="row" style={{ padding: "12px 24px", borderBottom: "1px solid var(--line)" }}>
        <div style={{ width: 280 }}><SearchBox label="Search actions and keys" value={find} change={setFind} /></div>
        <div className="grow" />
        {n > 0 && <Button kind="quiet" onClick={clear}>Discard</Button>}
        {resettable.length > 0 && view.actions.every((a) => a.default !== null) && <Button kind="quiet" onClick={() => setKeys(Object.fromEntries(view.actions.map((a) => [a.id, listed(a.default)!])))}>Default keys</Button>}
        <Button kind={n ? "primary" : "default"} onClick={() => void save()} blocked={running ? "Close the build first. It can rewrite this file while it runs." : wrong ? `${wrong.label} is outside its range` : !n && "Change something first"}>
          {n ? `Save ${n === 1 ? "1 change" : `${n} changes`}` : "Save"}
        </Button>
      </div>
      <div className="split-main" style={{ padding: "0 24px 24px" }}>
        {view.blocked && <div style={{ marginTop: 14 }}><Note>{view.blocked} Mouse settings can be changed already.</Note></div>}
        {view.has_sets && set !== "custom" && !view.blocked && (
          <div style={{ marginTop: 14 }}><Note>{changedKeys.length ? "Saving switches this build to your own keys, because its ready-made sets ignore the list below." : "This build uses one of its ready-made key sets. The list below takes over once you change a key."}</Note></div>
        )}
        {!words.length && (
          <section className="section" style={{ borderTop: 0, paddingBottom: 0 }}>
            <h2>Mouse and driving</h2>
            {view.options.map((o) => {
              const value = values[o.id] ?? o.value ?? "";
              const change = (v: string) => setValues((x) => ({ ...x, [o.id]: v }));
              const flag = o.values.length === 2 && o.values[0][0] === "1" && (value === "0" || value === "1");
              const bad = o.range && value !== "" && !(Number(value) >= o.range[0] && Number(value) <= o.range[1]);
              return (
                <Setting key={o.id} title={o.label} about={<>{o.about}{bad && <> <Tag tone="bad">Use {o.range![0]} to {o.range![1]}</Tag></>}</>}>
                  {flag ? <Switch label={o.label} on={value === "1"} change={(on) => change(on ? "1" : "0")} />
                    : o.range ? <input className="input" style={{ width: 120 }} aria-label={o.label} inputMode="decimal" spellCheck={false} placeholder="Build decides" value={value} onChange={(e) => change(e.target.value.replace(",", "."))} />
                    : <Select label={o.label} value={value || "(build)"} change={change} changed={o.id in values && value !== o.value} choices={[...(value ? [] : [{ value: "(build)", label: "Build decides" }]), ...o.values.map(([v, label]) => ({ value: v, label }))]} />}
                </Setting>
              );
            })}
          </section>
        )}
        {groups.map((g) => <section key={g} className="section" style={{ borderTop: 0, paddingBottom: 0 }}><h2>{g}</h2>{shown.filter((a) => a.group === g).map(row)}</section>)}
        {!shown.length && <Empty title="No action matches">Try a shorter search, or the name of a key.</Empty>}
        <p className="dim small" style={{ marginTop: 18 }}>Kept in <span className="mono selectable" style={{ overflowWrap: "anywhere" }}>{view.file}</span>{!view.exists && ", which saving creates"}.</p>
      </div>
    </>
  );
}
