import { ArrowRight, ExternalLink, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { call, openUrl } from "@/lib/api";
import { gb } from "@/lib/format";
import { attempt, confirm, editConfig, go, review, runningFor, toast, useApp, useBuild } from "@/lib/store";
import type { Plan, Recommendation } from "@/lib/types";
import { Button, Empty, Head, Loading, Note, Segments, Source, Tag } from "@/ui";
import { when } from "./options";

type Goal = "quality" | "balanced" | "smooth";
const goals: { value: Goal; label: string }[] = [{ value: "quality", label: "Best picture" }, { value: "balanced", label: "Balanced" }, { value: "smooth", label: "Smoothest" }];
let lastGoal: Goal = "balanced";

function Detail({ r, running, act, busy }: { r: Recommendation; running: boolean; act: (r: Recommendation) => void; busy: boolean }) {
  const a = r.action;
  return (
    <aside className="inspector wide" aria-label={r.title}>
      <h2 className="plain" style={{ fontSize: 15 }}>{r.title}</h2>
      <div className="row wrap" style={{ margin: "6px 0 14px", gap: 14 }}><Source origin={r.origin} />{r.unconfirmed && <Tag tone="warn" tip="The build's authors have not confirmed that this option changes anything.">Not confirmed to work</Tag>}</div>
      {r.planned.length > 0 && (
        <table className="table" style={{ marginBottom: 14 }}><tbody>{r.planned.map((p) => (
          <tr key={p.label}><td>{p.label}</td><td className="dim">{p.from}</td><td><ArrowRight aria-label="to" style={{ width: 13, color: "var(--text-3)", verticalAlign: -2 }} /></td><td><b>{p.to}</b></td></tr>
        ))}</tbody></table>
      )}
      <dl className="stack" style={{ gap: 12 }}>
        {([["Why", r.why], ["What you gain", r.benefit], ["What it costs", r.downside], ["Where this comes from", r.basis], ["When it counts", `${when[r.applies]}.`], ["Going back", r.undo]] as const).map(([k, v]) => (
          <div key={k}><dt className="dim small">{k}</dt><dd>{v}</dd></div>
        ))}
      </dl>
      <div style={{ marginTop: 18 }}>
        {a.kind === "settings" && <Button kind="primary" busy={busy} blocked={running && "Close the build first. It rewrites its options while it runs."} onClick={() => act(r)}>Review this change</Button>}
        {a.kind === "launch" && <Button kind="primary" busy={busy} onClick={() => act(r)}>Use this</Button>}
        {a.kind === "shader-heap" && <Button kind="primary" busy={busy} blocked={running && "Close the build first"} onClick={() => act(r)}>Ask the build to do it</Button>}
        {a.kind === "manual" && (a.open ? <Button icon={ExternalLink} onClick={() => act(r)}>Open Windows Settings</Button> : <p className="muted">This one is yours to do. VI Tweaks does not close other programs.</p>)}
      </div>
    </aside>
  );
}

export function Optimize() {
  const build = useBuild();
  const running = useApp((s) => !!runningFor(s, build?.id));
  const hardware = useApp((s) => s.hardware);
  const launch = useApp((s) => (build ? s.config.launch[build.id] : undefined));
  const [goal, setGoal] = useState(lastGoal);
  const [list, setList] = useState<Recommendation[] | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [open, setOpen] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(() => {
    if (!build) return;
    setFailed(null);
    call<Recommendation[]>("recommendations", { buildId: build.id, goal }).then((l) => {
      setList(l);
      // Unconfirmed options are offered, but never ticked for the user.
      setPicked(new Set(l.filter((r) => r.action.kind === "settings" && !r.unconfirmed).map((r) => r.id)));
      setOpen((o) => (l.some((r) => r.id === o) ? o : l[0]?.id ?? null));
    }, (e) => setFailed(String(e)));
  }, [build, goal, launch]);
  useEffect(() => { setList(null); }, [build?.id]);
  useEffect(load, [load]);

  if (!build) return <><Head title="Optimize" /><Empty title="No build chosen" actions={<Button onClick={() => go("builds")}>Open Builds</Button>}>Advice depends on which options your build really has.</Empty></>;

  const settings = list?.filter((r) => r.action.kind === "settings") ?? [];
  const chosen = settings.filter((r) => picked.has(r.id));
  const apply = async (which: Recommendation[], label: string) => {
    const changes = which.flatMap((r) => (r.action.kind === "settings" ? r.action.changes : []));
    const plan = await attempt("The changes were not prepared", () => call<Plan>("plan_settings", { buildId: build.id, changes, label }));
    if (plan && (await review(plan, <Changes list={which} />))) load();
  };
  const act = async (r: Recommendation) => {
    setBusy(true);
    const a = r.action;
    if (a.kind === "settings") await apply([r], r.title);
    if (a.kind === "launch") { await editConfig((c) => ({ ...c, launch: { ...c.launch, [build.id]: a.options } })); toast("good", "Saved", "Used the next time you start this build."); }
    if (a.kind === "manual" && a.open) await attempt("Windows Settings did not open", () => openUrl(a.open!));
    if (a.kind === "shader-heap" && await confirm({
      title: "Change the NVIDIA driver profile?", action: "Continue",
      body: <div className="stack"><p>{build.name} has its own command for this, and VI Tweaks runs it. Windows asks for administrator rights, because driver profiles are shared by the whole PC.</p><p>It changes the profile for this build only. This is not a file, so it does not appear in History. {r.undo}</p></div>,
    }) && (await attempt("The profile was not changed", async () => { await call("raise_shader_heap", { buildId: build.id }); return true; }))) toast("good", "The build reports the profile was changed");
    setBusy(false);
  };
  const gpu = hardware?.gpus[hardware.primary_gpu_index];
  const screen = hardware?.displays[0];
  const selected = list?.find((r) => r.id === open);
  return (
    <>
      <Head title="Optimize" actions={<><Segments label="Goal" value={goal} change={(g) => { lastGoal = g; setGoal(g); }} choices={goals} /><Button icon={RefreshCw} onClick={load} aria-label="Check again" /></>}>
        {gpu ? <>For {gpu.name} with {gb(gpu.dedicated_vram_mb)}{screen && `, showing ${screen.width}×${screen.height} at ${screen.refresh_hz} Hz`}. Only options {build.name} really has.</> : "Reading your hardware."}
      </Head>
      <div className="page-body flush">
        <div className="grow" style={{ display: "flex", flexDirection: "column", minHeight: 0 }}>
          <div className="split-main">
            {failed ? <div style={{ padding: 24 }}><Note tone="bad">{failed}<div className="row"><Button small onClick={load}>Try again</Button></div></Note></div>
              : !list ? <Loading>Checking your build's options</Loading>
              : !list.length ? <Empty title="Nothing to suggest">{build.launch === "none" ? "VI Tweaks does not know this build, so it cannot tell which options are safe to change." : "Your options already fit this goal. Pick another goal to see what would change."}</Empty>
              : list.map((r) => (
                <div key={r.id} className="list-row" aria-selected={open === r.id} onClick={() => setOpen(r.id)}>
                  {r.action.kind === "settings"
                    ? <input type="checkbox" className="check" aria-label={`Include “${r.title}”`} checked={picked.has(r.id)} onClick={(e) => e.stopPropagation()} onChange={(e) => { const next = new Set(picked); if (e.target.checked) next.add(r.id); else next.delete(r.id); setPicked(next); }} />
                    : <span style={{ width: 16, flex: "none" }} />}
                  <button className="grow" aria-expanded={open === r.id} onClick={() => setOpen(r.id)}>
                    <b>{r.title}</b>
                    <div className="muted small">{r.benefit}</div>
                  </button>
                  {r.unconfirmed ? <Tag tone="warn">Not confirmed</Tag> : r.action.kind === "manual" ? <Tag>Done by you</Tag> : r.action.kind === "shader-heap" ? <Tag>Needs administrator</Tag> : null}
                </div>
              ))}
            {list && list.length > 0 && <p className="dim small prose" style={{ padding: "14px 24px" }}>No gain is promised in numbers, because none was measured on your PC. Record a run on the Performance page before and after to see the real difference.</p>}
          </div>
          {settings.length > 0 && (
            <div className="row" style={{ padding: "10px 24px", borderTop: "1px solid var(--line)" }}>
              <span className="muted grow">{chosen.length} of {settings.length} option changes chosen</span>
              <Button kind="primary" blocked={running ? "Close the build first. It rewrites its options while it runs." : !chosen.length && "Tick at least one change"} onClick={() => void apply(chosen, `Optimize for ${goals.find((g) => g.value === goal)!.label.toLowerCase()}`)}>Review {chosen.length === 1 ? "1 change" : `${chosen.length} changes`}</Button>
            </div>
          )}
        </div>
        {selected && <Detail r={selected} running={running} busy={busy} act={(r) => void act(r)} />}
      </div>
    </>
  );
}

const Changes = ({ list }: { list: Recommendation[] }) => (
  <table className="table"><tbody>{list.flatMap((r) => r.planned.map((p) => <tr key={r.id + p.label}><td>{p.label}</td><td className="dim">{p.from}</td><td className="dim">to</td><td><b style={{ color: "var(--text)" }}>{p.to}</b></td></tr>))}</tbody></table>
);
