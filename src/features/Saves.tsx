import { FolderOpen, HardDriveDownload, HardDriveUpload, Save } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { chooseBuild } from "@/app/frame";
import { call, reveal } from "@/lib/api";
import { ago, bytes } from "@/lib/format";
import { attempt, confirm, editConfig, go, review, toast, useApp, useBuild } from "@/lib/store";
import type { BuildSaves, Plan, SaveSet } from "@/lib/types";
import { Button, Empty, Head, Loading, Note, Switch, Tag } from "@/ui";

type From = { kind: "build" | "aside"; id: string } | { kind: "backup"; id: string; backup: string } | { kind: "picked" };
const when = (unix: number | null | undefined) => (unix ? ago(unix * 1000) : "at an unknown time");
const count = (s: SaveSet) => (s.slots.length === 1 ? "1 save" : `${s.slots.length} saves`);
/** One line that tells two sets apart. */
const summary = (s: SaveSet) => {
  const top = s.slots[0];
  return top ? `${count(s)}, newest ${top.name ? `“${top.name}”` : top.id} ${when(top.saved_unix)}` : "Settings only, no saved games";
};
const why = { asked: "Made by you", "before-replace": "Made before your saves were replaced", "before-start": "Made before a start" } as const;

function Slots({ set }: { set: SaveSet }) {
  if (!set.slots.length) return <p className="muted">No saved games yet. Once the game saves, they are listed here.</p>;
  return (
    <table className="table" style={{ marginTop: 6 }}>
      <thead><tr><th>Mission</th><th>Slot</th><th className="r">Saved</th><th className="r">Size</th></tr></thead>
      <tbody>{set.slots.map((s) => (
        <tr key={s.id}>
          <td><div className="row">{s.name ?? <span className="dim">Name could not be read</span>}{s.autosave && <Tag>Autosave</Tag>}</div></td>
          <td className="muted mono">{s.id}</td>
          <td className="r" style={{ whiteSpace: "nowrap" }} title={s.saved_unix ? new Date(s.saved_unix * 1000).toLocaleString() : undefined}>{when(s.saved_unix)}</td>
          <td className="r" style={{ whiteSpace: "nowrap" }}>{bytes(s.bytes)}</td>
        </tr>
      ))}</tbody>
    </table>
  );
}

export function Saves() {
  const build = useBuild();
  const builds = useApp((s) => s.report.builds);
  const running = useApp((s) => s.live.running);
  const automatic = useApp((s) => s.config.back_up_saves);
  const [all, setAll] = useState<BuildSaves[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const load = useCallback(() => void attempt("Your saves could not be read", () => call<BuildSaves[]>("saves")).then((l) => setAll(l ?? [])), []);
  useEffect(load, [load, builds, running.length]);

  if (!builds.length) return <><Head title="Saves" /><Empty title="No build yet" actions={<Button onClick={() => go("builds")}>Open Builds</Button>}>Saves belong to a build. Add one first.</Empty></>;
  const of = (id: string) => all?.find((b) => b.build_id === id);
  const name = (id: string) => builds.find((b) => b.id === id)?.name ?? "Another build";
  const here = build && of(build.id);
  const isRunning = (id: string) => running.some((r) => r.build_id === id);
  const blocked = build && isRunning(build.id) ? "Close the build first. It writes these while it runs." : false;
  const act = async (id: string, run: () => Promise<unknown>) => { setBusy(id); await run(); setBusy(null); load(); };
  const use = (id: string, from: From, set: SaveSet) => act(id, async () => {
    if (!build) return;
    const p = await attempt("The saves were not prepared", () => call<{ plan: Plan; warnings: string[] }>("plan_saves", { buildId: build.id, from }));
    if (!p) return;
    const had = here?.set && here.set.slots.length > 0;
    await review(p.plan, (
      <div className="stack">
        <p>{build.name} will have: {summary(set)}.</p>
        <p>{had ? `What it has now (${summary(here.set!)}) is backed up first and leaves the game's list.` : "It has no saved games now, so none are replaced."}</p>
        {p.warnings.map((w) => <Note key={w} tone="warn">{w}</Note>)}
      </div>
    ), [`${build.name} now uses these saves`, had ? "The ones it had are under Backups." : undefined]);
  });
  const backUp = () => act("back-up", async () => {
    if (await attempt("No backup was made", async () => { await call("back_up_saves", { buildId: build!.id }); return true; })) toast("good", "Saves backed up");
  });
  const save = (backup: string | null) => act(`export-${backup}`, async () => {
    if (await attempt("The zip was not saved", () => call<boolean>("export_saves", { buildId: build!.id, backup }))) toast("good", "Saved as a zip");
  });
  const bring = () => act("bring", async () => {
    const picked = await attempt("That file cannot be used", () => call<{ name: string; set: SaveSet } | null>("pick_saves"));
    if (picked) await use("bring", { kind: "picked" }, picked.set);
  });
  const drop = async (b: BuildSaves["backups"][number]) => {
    if (!(await confirm({ title: "Delete this backup for good?", action: "Delete", danger: true, body: <p>{summary(b.set)}. This cannot be undone. The saves in use are not touched.</p> }))) return;
    await act(b.id, () => attempt("The backup was not deleted", () => call("delete_save_backup", { buildId: build!.id, backup: b.id })));
  };
  // Builds that share a folder, or hold the very same saves, would only repeat each other here.
  const seen = new Set([here?.set?.digest]);
  const others = (all ?? []).filter((b) => b.build_id !== build?.id && b.set && b.set.slots.length > 0 && !here?.shared_with.includes(name(b.build_id)) && !seen.has(b.set.digest) && seen.add(b.set.digest));
  const same = (digest: string) => (all ?? []).filter((b) => b.set?.digest === digest).map((b) => name(b.build_id));

  return (
    <>
      <Head title="Saves" actions={<><Button icon={HardDriveUpload} busy={busy === "bring"} blocked={blocked || (!here?.set && "Start this build once first")} onClick={() => void bring()}>Use a zip</Button><Button icon={FolderOpen} blocked={!here?.set?.bytes && "There is no saves folder yet"} onClick={() => void attempt("Explorer could not open it", () => reveal("saves", build!.id))}>Open folder</Button></>}>
        Every build keeps its own saves. Back them up, or carry them from one build to another.
      </Head>
      <div className="page-body flush">
        <div role="list" aria-label="Builds" style={{ width: 272, flex: "none", overflowY: "auto", borderRight: "1px solid var(--line)" }}>
          {builds.map((b) => {
            const s = of(b.id)?.set;
            return (
              <button key={b.id} className="list-row" style={{ paddingLeft: 18, paddingRight: 14 }} aria-pressed={b.id === build?.id} onClick={() => chooseBuild(b.id)}>
                <div className="grow">
                  <div className="row between"><b className="clip">{b.name}</b>{isRunning(b.id) && <Tag tone="good">Running</Tag>}</div>
                  <div className="dim small clip">{!all ? "Reading" : s?.slots.length ? `${count(s)}, ${when(s.newest_unix)}` : "No saved games"}</div>
                </div>
              </button>
            );
          })}
        </div>
        {!build ? <Empty title="Choose a build">Pick one on the left to see its saves.</Empty> : !all ? <Loading>Reading your saves</Loading> : !here?.set ? (
          <Empty title="No saves found for this build" actions={<Button onClick={load}>Look again</Button>}>{here?.problem ?? "Start it once, so it makes its folders."}</Empty>
        ) : (
          <div className="split-main" style={{ padding: "0 24px 24px" }}>
            <section className="section" style={{ borderTop: 0 }}>
              <div className="row between">
                <div><h2 className="plain">In {build.name}</h2><p className="muted">{summary(here.set)}</p></div>
                <div className="row">
                  <Button small icon={HardDriveDownload} busy={busy === "export-null"} blocked={!here.set.bytes && "There is nothing to save yet"} onClick={() => void save(null)}>Save as a zip</Button>
                  <Button small kind="primary" icon={Save} busy={busy === "back-up"} blocked={!here.set.bytes && "There is nothing to back up yet"} onClick={() => void backUp()}>Back up now</Button>
                </div>
              </div>
              {here.shared_with.length > 0 && <div style={{ marginTop: 10 }}><Note>{here.shared_with.join(", ")} keeps its saves in the same folder, so anything done here counts for both.</Note></div>}
              {here.set.damaged.length > 0 && <div style={{ marginTop: 10 }}><Note tone="warn">{here.set.damaged.join(", ")} could not be read in full. The game will most likely skip it.</Note></div>}
              <Slots set={here.set} />
            </section>
            <section className="section">
              <h2>Use saves from another build</h2>
              <p>The whole set is copied, because the game keeps a player file that belongs with the saves. The other build keeps its own.</p>
              {others.map((o) => (
                <div key={o.build_id} className="setting">
                  <div className="what"><h3>{same(o.set!.digest).join(", ")}</h3><p>{summary(o.set!)}</p></div>
                  <Button small busy={busy === o.build_id} blocked={blocked || (isRunning(o.build_id) && "Close that build first, so its saves are complete")} onClick={() => void use(o.build_id, { kind: "build", id: o.build_id }, o.set!)}>Use here</Button>
                </div>
              ))}
              {here.aside && (
                <div className="setting">
                  <div className="what"><h3>Set aside by a launcher</h3><p>{summary(here.aside)}. Found in the “saves.old” folder of this build.</p></div>
                  <Button small busy={busy === "aside"} blocked={blocked} onClick={() => void use("aside", { kind: "aside", id: build.id }, here.aside!)}>Use here</Button>
                </div>
              )}
              {!others.length && !here.aside && <p className="dim">No other build has different saved games.</p>}
            </section>
            <section className="section">
              <h2>Backups</h2>
              <div className="setting">
                <div className="what"><h3>Back up before every start</h3><p>For any build started from VI Tweaks. Skipped when nothing changed. The newest 10 of these are kept per build, and backups you make yourself are never removed.</p></div>
                <Switch label="Back up before every start" on={automatic} change={(on) => void editConfig((c) => ({ ...c, back_up_saves: on }))} />
              </div>
              {here.backups.map((b) => (
                <div key={b.id} className="setting">
                  <div className="what"><h3>{ago(b.created_at)}</h3><p>{summary(b.set)}. {why[b.reason]}.</p></div>
                  <Button small busy={busy === `export-${b.id}`} onClick={() => void save(b.id)}>Save as a zip</Button>
                  <Button small busy={busy === b.id} blocked={blocked || (b.set.digest === here.set!.digest && "These are the saves in use")} onClick={() => void use(b.id, { kind: "backup", id: build.id, backup: b.id }, b.set)}>Put back</Button>
                  <Button small kind="danger" onClick={() => void drop(b)}>Delete</Button>
                </div>
              ))}
              {!here.backups.length && <p className="dim" style={{ marginTop: 8 }}>None yet for this build.</p>}
            </section>
          </div>
        )}
      </div>
    </>
  );
}
