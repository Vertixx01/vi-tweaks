import { FolderOpen, Hammer, HardDriveDownload, HardDriveUpload, Package, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { call, openUrl, reveal } from "@/lib/api";
import { ago, bytes, gb } from "@/lib/format";
import { useDetail } from "@/lib/look";
import { attempt, confirm, go, review, runningFor, toast, useApp, useBuild } from "@/lib/store";
import type { CacheView, CompileReport, HeapView, Plan, ShaderPackInfo } from "@/lib/types";
import { Button, Empty, Head, IconButton, Loading, Note, Segments, Tag } from "@/ui";
import { JobBar, runJob } from "./job";

const nameOf = (v: CacheView, ids: string[]) => ids.map((id) => v.info.parts.find((p) => p.id === id)?.name ?? id).join(", ");

function Cache({ view, buildId, blocked, reload }: { view: CacheView; buildId: string; blocked: string | false; reload: () => void }) {
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<string | null>(null);
  const parts = view.info.parts;
  const chosen = parts.filter((p) => picked.has(p.id) && p.bytes > 0);
  const act = async (id: string, run: () => Promise<unknown>) => { setBusy(id); await run(); setBusy(null); reload(); };
  const clear = async () => {
    const ids = chosen.map((p) => p.id);
    if (!(await confirm({
      title: `Clear ${nameOf(view, ids).toLowerCase()}?`, action: "Clear",
      body: <div className="stack"><ul className="stack" style={{ gap: 4 }}>{chosen.map((p) => <li key={p.id}><b>{p.name}</b>, {bytes(p.bytes)}. {p.if_cleared}</li>)}</ul>
        <p>Everything is moved into a backup, not deleted, so you can put it back. Space is only freed once you delete that backup.</p>
        {view.shared_with.length > 0 && <Note tone="warn">{view.shared_with.join(", ")} uses the same cache, so this affects it too.</Note>}</div>,
    }))) return;
    await act("clear", async () => {
      if (await attempt("The cache was not cleared", () => call("cache_clear", { buildId, parts: ids }))) { setPicked(new Set()); toast("good", "Cleared", "A backup was kept."); }
    });
  };
  const restore = async (b: CacheView["backups"][number]) => {
    if (!(await confirm({ title: "Put this backup back?", action: "Restore", body: <p>{nameOf(view, b.parts)} from {ago(b.created_at)} ({bytes(b.bytes)}). What the cache holds now becomes a backup of its own.</p> }))) return;
    await act(b.id, async () => { if (await attempt("The backup was not restored", async () => { await call("cache_restore", { buildId, backup: b.id }); return true; })) toast("good", "Backup restored"); });
  };
  const drop = async (b: CacheView["backups"][number]) => {
    if (!(await confirm({ title: "Delete this backup for good?", action: "Delete", danger: true, body: <p>{nameOf(view, b.parts)} from {ago(b.created_at)}. This frees {bytes(b.bytes)} and cannot be undone. The cache in use is not touched.</p> }))) return;
    await act(b.id, async () => { if (await attempt("The backup was not deleted", async () => { await call("cache_delete_backup", { buildId, backup: b.id }); return true; })) toast("good", `Freed ${bytes(b.bytes)}`); });
  };
  return (
    <>
      <section className="section">
        <div className="row between">
          <div><h2 className="plain">Cache in use</h2><p className="muted num">{view.info.exists ? `${bytes(view.info.total_bytes)} in total, last written ${ago(view.info.newest_unix && view.info.newest_unix * 1000)}` : "Empty. It fills up when you preload or play."}</p></div>
          <div className="row"><Button small icon={FolderOpen} onClick={() => void attempt("Explorer could not open it", () => reveal("cache", buildId))}>Open folder</Button>
            <Button small kind={chosen.length ? "danger" : "default"} busy={busy === "clear"} blocked={blocked || (!chosen.length && "Tick what to clear first")} onClick={() => void clear()}>Clear</Button></div>
        </div>
        <table className="table" style={{ marginTop: 8 }}>
          <thead><tr><th style={{ width: 30 }} /><th>Part</th><th>If you clear it</th><th className="r">Files</th><th className="r">Size</th></tr></thead>
          <tbody>{parts.map((p) => (
            <tr key={p.id}>
              <td>{p.clearable && <input type="checkbox" className="check" aria-label={p.name} disabled={!p.bytes} checked={picked.has(p.id)} onChange={(e) => { const n = new Set(picked); if (e.target.checked) n.add(p.id); else n.delete(p.id); setPicked(n); }} />}</td>
              <td style={{ whiteSpace: "nowrap" }}>{p.name}</td><td className="muted">{p.clearable ? p.if_cleared : "Left alone. Clearing it gains nothing."}</td><td className="r">{p.files.toLocaleString()}</td><td className="r" style={{ whiteSpace: "nowrap" }}>{bytes(p.bytes)}</td>
            </tr>
          ))}</tbody>
        </table>
      </section>
      <section className="section">
        <h2>Backups</h2>
        {view.backups.length ? view.backups.map((b) => (
          <div key={b.id} className="setting">
            <div className="what"><h3>{nameOf(view, b.parts)}</h3><p className="num">{ago(b.created_at)}, {bytes(b.bytes)}</p></div>
            <Button small busy={busy === b.id} blocked={blocked} onClick={() => void restore(b)}>Restore</Button>
            <Button small kind="danger" busy={busy === b.id} onClick={() => void drop(b)}>Delete</Button>
          </div>
        )) : <p>None. Clearing a part of the cache creates one.</p>}
      </section>
    </>
  );
}

function Preload({ buildId, name, blocked, can, done }: { buildId: string; name: string; blocked: string | false; can: boolean; done: () => void }) {
  const working = useApp((s) => !!s.jobs.preload);
  const run = async () => {
    const r = await runJob("preload", "Preloading did not start", () => call<{ cancelled: boolean; code: number | null; last: string }>("preload", { buildId }));
    if (!r) return;
    if (r.cancelled) toast("info", "Preloading stopped", "What was finished is kept.");
    else if (r.code === 0) toast("good", "Preloading finished", r.last || undefined);
    else toast("bad", "Preloading ended with an error", r.last || `Code ${r.code}`);
    done();
  };
  return (
    <section className="section" style={{ borderTop: 0, paddingTop: 0 }}>
      <h2>Preload</h2>
      <p>{can ? `Uses ${name}'s own command to prepare shaders before you play, so fewer are built mid-game. It can take a long time and keeps the processor busy.` : `${name} has no command to prepare shaders ahead of time.`}</p>
      {working ? <JobBar job="preload" /> : can && <Button kind="primary" blocked={blocked} onClick={() => void run()}>Start preloading</Button>}
    </section>
  );
}

interface Offer { label: { build_family: string; build_version: string | null; gpu: string; driver: string; created_at: string }; warnings: string[] }
function Move({ buildId, blocked, done }: { buildId: string; blocked: string | false; done: () => void }) {
  const working = useApp((s) => !!s.jobs.cache);
  const save = async () => { if (await runJob("cache", "The cache was not saved", () => call<boolean>("cache_export", { buildId }))) toast("good", "Cache saved"); };
  const bring = async () => {
    const offer = await attempt("That file cannot be used", () => call<Offer | null>("cache_import_pick", { buildId }));
    if (!offer) return;
    const { label, warnings } = offer;
    if (!(await confirm({
      title: "Use this cache?", action: "Import", body: (
        <div className="stack"><dl className="facts"><dt>Graphics card</dt><dd>{label.gpu}</dd><dt>Driver</dt><dd>{label.driver}</dd><dt>Build</dt><dd>{label.build_family} {label.build_version}</dd><dt>Saved</dt><dd>{ago(label.created_at)}</dd></dl>
          {warnings.map((w) => <Note key={w} tone="warn">{w}</Note>)}<p>What the cache holds now becomes a backup first.</p></div>
      ),
    }))) return;
    const n = await runJob("cache", "The cache was not imported", () => call<number>("cache_import", { buildId }));
    if (n !== undefined) { toast("good", "Cache imported", `${n.toLocaleString()} files`); done(); }
  };
  return (
    <section className="section">
      <h2>Keep a copy</h2>
      <p>Save the cache to a file, for example before reinstalling Windows. Compiled pipelines only work with the same card and driver.</p>
      {working ? <JobBar job="cache" text={(n) => `${n.toLocaleString()} files`} /> : (
        <div className="row"><Button icon={HardDriveDownload} blocked={blocked} onClick={() => void save()}>Save to a file</Button><Button icon={HardDriveUpload} blocked={blocked} onClick={() => void bring()}>Import</Button></div>
      )}
    </section>
  );
}

const heapSize = (mb: number | null) => (mb === null ? "512 MB, the driver's own size" : mb % 1024 ? `${mb} MB` : `${mb / 1024} GB`);
/** Memory NVIDIA's driver keeps for shaders. Too little of it is a common cause of "device lost" crashes. */
function ShaderMemory({ buildId, name, blocked }: { buildId: string; name: string; blocked: string | false }) {
  const [view, setView] = useState<HeapView | null>(null);
  const [size, setSize] = useState("2048");
  const [busy, setBusy] = useState(false);
  const load = useCallback(() => void call<HeapView | null>("shader_heap", { buildId }).then(setView, () => setView(null)), [buildId]);
  useEffect(() => { setView(null); load(); }, [load]);
  if (!view) return null;
  const same = view.now?.every((e) => e.mb === Number(size));
  const change = async () => {
    if (!(await confirm({
      title: "Change the NVIDIA driver profile?", action: "Continue",
      body: <div className="stack"><p>{name} has its own command for this, and VI Tweaks runs it. Windows asks for administrator rights, because driver profiles are shared by the whole PC.</p>
        <p>{view.now ? `It applies to every program named ${view.now.map((e) => e.program).join(", ")}, in whichever folder.` : "It applies to this build's program name."} It is not a file, so it does not appear in History. To go back, pick the other size here, or remove the profile with the build's own command.</p></div>,
    }))) return;
    setBusy(true);
    if (await attempt("The profile was not changed", async () => { await call("raise_shader_heap", { buildId, mb: Number(size) }); return true; })) toast("good", "The build reports the profile was changed", "It counts from the next start.");
    setBusy(false);
    load();
  };
  return (
    <section className="section">
      <h2>Driver shader memory</h2>
      <p>What NVIDIA's driver keeps free for shaders. When it fills up, the game can stop with error 0x887A0005. More of it leaves a little less for textures, and does not change the frame rate.</p>
      {view.now ? <dl className="facts" style={{ margin: "8px 0 12px" }}>{view.now.map((e) => <div key={e.program} style={{ display: "contents" }}><dt title={e.profile ? `Driver profile “${e.profile}”` : "In no driver profile"}>{e.program}</dt><dd>{heapSize(e.mb)}</dd></div>)}</dl>
        : <p className="dim" style={{ margin: "6px 0 12px" }}>This build cannot say what it is set to now.</p>}
      <div className="row">
        {view.sizes.length > 0 && <Segments label="Driver shader memory" value={size} change={setSize} choices={view.sizes.map((mb) => ({ value: String(mb), label: heapSize(mb) }))} />}
        <Button small busy={busy} blocked={blocked || (same && "It is already this size")} onClick={() => void change()}>{view.sizes.length ? "Set" : "Let the build raise it"}</Button>
      </div>
    </section>
  );
}

function Driver() {
  const [list, setList] = useState<{ name: string; path: string; bytes: number }[] | null>(null);
  useEffect(() => { call<typeof list>("driver_caches").then(setList, () => setList([])); }, []);
  return (
    <section className="section">
      <h2>Driver caches</h2>
      <p>Shared by every game, so VI Tweaks only shows their size. Windows can clear its own part under Temporary files.</p>
      {list?.length ? <dl className="facts num">{list.map((d) => <div key={d.path} style={{ display: "contents" }}><dt title={d.path}>{d.name}</dt><dd>{bytes(d.bytes)}</dd></div>)}</dl> : list && <p className="dim">None found.</p>}
      <div style={{ marginTop: 10 }}><Button small onClick={() => void attempt("Windows Settings did not open", () => openUrl("ms-settings:storagesense"))}>Open storage settings</Button></div>
    </section>
  );
}

function BundledPack({ buildId, can, name, blocked }: { buildId: string; can: boolean; name: string; blocked: string | false }) {
  const [info, setInfo] = useState<ShaderPackInfo | null>(null);
  const [report, setReport] = useState<CompileReport | null>(null);
  const [busy, setBusy] = useState(false);
  const shaderJob = useApp((s) => !!s.jobs.shaders);
  const load = useCallback(() => {
    void call<ShaderPackInfo>("bundled_shaders_info").then(setInfo, () => setInfo(null));
  }, []);
  useEffect(load, [load]);
  if (!info?.available || !info.hlsl_count) return null;
  const compile = async () => {
    setBusy(true);
    const res = await runJob("shaders", "The VI Tweaks shader pack could not be compiled", () => call<CompileReport>("compile_bundled_shaders"));
    if (res) {
      setReport(res);
      toast("good", `Compiled ${res.compiled.length} replacement shaders`);
      load();
    }
    setBusy(false);
  };
  const install = async () => {
    setBusy(true);
    const plan = await runJob("shaders", "The VI Tweaks shader pack could not be prepared", () => call<Plan>("plan_bundled_shaders", { buildId }));
    setBusy(false);
    if (plan) {
      await review(plan, <p>{name} will load these {info.hlsl_count} HLSL replacement shaders ({info.views_count} RT view maps, {info.interface_count} interfaces) from <code>shader-replace\</code>. Originals are backed up first.</p>);
      load();
    }
  };
  return (
    <section className="section">
      <div className="row between" style={{ flexWrap: "wrap", gap: 10 }}>
        <div className="row" style={{ flexWrap: "wrap" }}><h2 className="plain">VI Tweaks shader pack</h2><Tag tone="info" icon={Package}>{info.hlsl_count} HLSL</Tag>{info.compiled_count === info.hlsl_count && <Tag tone="good">Ready</Tag>}</div>
        <div className="row" style={{ flexWrap: "wrap" }}>
          <Button small icon={FolderOpen} onClick={() => void attempt("Explorer could not open it", () => reveal("bundled-shaders"))}>Open HLSL</Button>
          <Button small icon={Hammer} busy={busy || shaderJob} blocked={!info.compiler && "Install the Windows SDK (dxc.exe) to compile"} onClick={() => void compile()}>Compile pack</Button>
          <Button small kind="primary" busy={busy || shaderJob} blocked={!can ? `${name} does not load replacement shaders` : blocked || (!info.compiler && "Install the Windows SDK (dxc.exe) to compile")} onClick={() => void install()}>Install to {name}</Button>
        </div>
      </div>
      <p className="muted prose">Ported VODKA HLSL replacement shaders for VI Tweaks ({info.hlsl_count} shaders across SM 6.6 compute, pixel, vertex, and mesh stages, {info.include_count} <code>.hlsli</code> headers, {info.views_count} <code>.views</code>, {info.interface_count} <code>.interface</code>; {bytes(info.source_bytes)} source). {info.retired_excluded} retired upstream shaders with known issues are excluded. {info.compiled_count > 0 && `${info.compiled_count} / ${info.hlsl_count} compiled cleanly to DXIL.`}</p>
      <JobBar job="shaders" text={(done, total) => total ? `Compiled ${done} / ${total} HLSL shaders` : "Compiling shaders"} />
      {!info.compiler && <Note tone="warn">The DirectX shader compiler (dxc.exe) was not found. It comes with the Windows SDK.</Note>}
      {report && report.errors.length > 0 && report.errors.map((e) => <Note key={e} tone="bad"><pre className="mono selectable" style={{ margin: 0, whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{e}</pre></Note>)}
      <details style={{ marginTop: 10 }}>
        <summary className="small muted">Inspect all {info.entries.length} bundled HLSL sources</summary>
        <div style={{ overflowX: "auto", marginTop: 6 }}>
          <table className="table">
            <thead><tr><th>Shader</th><th>Stage</th><th>Sidecars</th><th className="r">HLSL</th><th className="r">DXIL</th></tr></thead>
            <tbody>
              {info.entries.map((e) => (
                <tr key={e.name}>
                  <td className="mono">{e.name}</td>
                  <td>{e.stage}</td>
                  <td>{[e.has_views && ".views", e.has_interface && ".interface"].filter(Boolean).join(", ") || "–"}</td>
                  <td className="r dim">{bytes(e.source_bytes)}</td>
                  <td className="r">{e.compiled_bytes != null ? bytes(e.compiled_bytes) : <span className="dim">uncompiled</span>}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </section>
  );
}

function Custom({ buildId, can, name, blocked }: { buildId: string; can: boolean; name: string; blocked: string | false }) {
  const [report, setReport] = useState<CompileReport | null>(null);
  const [busy, setBusy] = useState(false);
  const check = async () => { setBusy(true); setReport((await attempt("Your shaders could not be read", () => call<CompileReport>("compile_shaders"))) ?? null); setBusy(false); };
  const add = async () => {
    setBusy(true);
    const plan = await attempt("Your shaders were not added", () => call<Plan>("plan_shaders", { buildId }));
    setBusy(false);
    if (plan) await review(plan, <p>{name} loads these in place of the game's own shaders at its next start. A wrong one can break the picture or stop the build from starting.</p>);
  };
  return (
    <section className="section">
      <div className="row between"><h2 className="plain">Your own shaders</h2>
        <div className="row"><Button small icon={FolderOpen} onClick={() => void attempt("Explorer could not open it", () => reveal("custom-shaders"))}>Open folder</Button><Button small icon={Hammer} busy={busy} onClick={() => void check()}>Compile</Button>
          <Button small blocked={!can ? `${name} does not load replacement shaders` : blocked || (!report?.compiled.length && "Compile first")} onClick={() => void add()}>Add to the build</Button></div></div>
      <p className="muted prose">For people who write HLSL. Name each file after the shader it replaces, for example <code>0123456789abcdef.pixel.hlsl</code>. Files are compiled and checked on this PC, and only your own are used.</p>
      {report && (
        <div className="stack" style={{ marginTop: 12 }}>
          {!report.compiler && <Note tone="warn">The DirectX shader compiler (dxc.exe) was not found. It comes with the Windows SDK.</Note>}
          {report.compiler && !report.compiled.length && !report.errors.length && <Note>The folder has no <code>.hlsl</code> files yet.</Note>}
          {report.compiled.map((c) => <div key={c.name} className="row"><Tag tone="good">Compiled</Tag><span className="mono">{c.name}</span><span className="dim">{bytes(c.bytes)}</span></div>)}
          {report.errors.map((e) => <Note key={e} tone="bad"><pre className="mono selectable" style={{ margin: 0, whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{e}</pre></Note>)}
        </div>
      )}
    </section>
  );
}

export function Shaders() {
  const build = useBuild();
  const detail = useDetail();
  const running = useApp((s) => !!runningFor(s, build?.id));
  const job = useApp((s) => (s.jobs.preload || s.jobs.cache ? "Wait for the current job to finish" : null));
  const free = useApp((s) => s.sensors?.vram_total_mb);
  const nvidia = useApp((s) => s.hardware?.gpus[s.hardware.primary_gpu_index]?.vendor === "Nvidia");
  const [view, setView] = useState<CacheView | null>(null);
  const [none, setNone] = useState<string | null>(null);
  const load = useCallback(() => {
    if (!build) return;
    call<CacheView>("cache_info", { buildId: build.id }).then((v) => { setView(v); setNone(null); }, (e) => { setView(null); setNone(String(e)); });
  }, [build]);
  useEffect(() => { setView(null); setNone(null); load(); }, [load]);
  if (!build) return <><Head title="Shaders" /><Empty title="No build chosen" actions={<Button onClick={() => go("builds")}>Open Builds</Button>}>Each build keeps its own shader cache.</Empty></>;
  const blocked = running ? "Close the build first. It is using these files." : job ?? false;
  return (
    <>
      <Head title="Shaders" actions={<IconButton label="Measure again" icon={RefreshCw} onClick={load} />}>Shaders are translated once and kept on disk. A full cache means less stutter{free?.state === "known" && free.value < 9000 ? `, which matters most with ${gb(free.value)} of card memory` : ""}.</Head>
      <div className="page-body flush">
        <div className="split-main" style={{ padding: "0 24px 24px" }}>
          {running && <div style={{ marginTop: 14 }}><Note>{build.name} is running, so its cache can be looked at but not changed.</Note></div>}
          {none ? <section className="section"><h2>Cache in use</h2><p>{none}</p></section> : !view ? <Loading>Measuring the cache</Loading> : <Cache view={view} buildId={build.id} blocked={blocked} reload={load} />}
          <BundledPack buildId={build.id} name={build.name} can={!!detail?.can.custom_shaders} blocked={blocked} />
          <Custom buildId={build.id} name={build.name} can={!!detail?.can.custom_shaders} blocked={blocked} />
        </div>
        <aside className="inspector" aria-label="Cache tools">
          <Preload buildId={build.id} name={build.name} can={!!detail?.can.preload} blocked={blocked} done={load} />
          {view && <Move buildId={build.id} blocked={blocked} done={load} />}
          {nvidia && <ShaderMemory key={build.id} buildId={build.id} name={build.name} blocked={running && "Close the build first"} />}
          <Driver />
        </aside>
      </div>
    </>
  );
}
