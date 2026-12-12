import { Download, ExternalLink, FilePlus2, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { call, openUrl } from "@/lib/api";
import { bytes } from "@/lib/format";
import { useDetail } from "@/lib/look";
import { attempt, confirm, go, review, runningFor, set, toast, useApp, useBuild } from "@/lib/store";
import type { Library, OwnLibrary, Plan } from "@/lib/types";
import { Button, Empty, Head, IconButton, Loading, Note, Tag } from "@/ui";
import { JobBar, runJob } from "./job";
import { OptionRow, SaveEdits, useEdits } from "./options";

const RELATED = /upscal|dlss|fsr|xess|frame.?gen|reflex|anti.?lag|sharpen|taa|aspect|super.?res|ray.?recon/i;
const makers: Record<string, string> = { nvidia: "NVIDIA", amd: "AMD", intel: "Intel" };

function Row({ l, buildId, running, reload, vendor }: { l: Library; buildId: string | null; running: boolean; reload: () => void; vendor: string | undefined }) {
  const online = useApp((s) => s.config.online);
  const working = useApp((s) => !!s.jobs[`library-${l.id}`]);
  const [busy, setBusy] = useState(false);
  const t = l.target;
  const wrongCard = l.vendors.length > 0 && !!vendor && !l.vendors.includes(vendor.toLowerCase());
  const fetch = async () => {
    const ok = await confirm({
      title: `Download ${l.label} ${l.version}?`, action: "Download", body: (
        <div className="stack">
          <p>From {l.publisher}'s own release page. Each file has to match a SHA-256 recorded in VI Tweaks{l.signer ? `, and be signed by ${l.signer}` : ""}, or it is thrown away.</p>
          {l.caution && <Note tone="warn">{l.caution}</Note>}
          <p>It is kept in VI Tweaks' own folder. Nothing goes into a build until you install it.</p>
        </div>
      ),
    });
    if (!ok) return;
    const done = await runJob(`library-${l.id}`, `${l.label} was not downloaded`, async () => { await call("download_library", { id: l.id }); return true; });
    if (done) toast("good", `${l.label} downloaded`, "Every file was checked.");
    reload();
  };
  const install = async () => {
    setBusy(true);
    const plan = await attempt("It cannot be installed here", () => call<Plan>("plan_library", { id: l.id, buildId }));
    setBusy(false);
    if (plan && (await review(plan, l.caution && <Note tone="warn">{l.caution}</Note>))) reload();
  };
  return (
    <div className="setting" style={{ alignItems: "flex-start" }}>
      <div className="what">
        <h3>{l.label} <span className="dim num" style={{ fontWeight: 400 }}>{l.version}</span></h3>
        <p>{l.about}</p>
        <div className="row wrap" style={{ marginTop: 5, gap: "2px 14px" }}>
          {t?.up_to_date ? <Tag tone="good">Installed</Tag> : t?.installed ? <Tag tone="info">{t.installed} installed</Tag> : t && !t.blocked && <Tag>Not installed</Tag>}
          {l.signer ? <Tag tip={`Windows confirms the files were signed by ${l.signer}.`}>Signed by {l.signer}</Tag> : <Tag tone="warn" tip={l.caution}>Not signed</Tag>}
          {wrongCard && <Tag tone="warn">For {l.vendors.map((v) => makers[v] ?? v).join(" and ")} cards only</Tag>}
          {l.downloaded && <Tag>Downloaded, {bytes(l.bytes)}</Tag>}
        </div>
        {t?.blocked && <p style={{ marginTop: 4 }}>{t.blocked}</p>}
        {working && <div style={{ marginTop: 8 }}><JobBar job={`library-${l.id}`} text={(d, total) => (total ? `${bytes(d)} of ${bytes(total)}` : bytes(d))} /></div>}
      </div>
      {!working && (l.downloaded
        ? <Button kind={t?.up_to_date || t?.blocked || wrongCard ? "default" : "primary"} busy={busy} blocked={!buildId ? "Choose a build first" : running ? "Close the build first" : t?.blocked ?? (t?.up_to_date && "This version is already installed")} onClick={() => void install()}>Install</Button>
        : <Button icon={Download} blocked={!online && "Going online is turned off in Settings"} onClick={() => void fetch()}>Download</Button>)}
    </div>
  );
}

export function Upscaling() {
  const build = useBuild();
  const [version, setVersion] = useState(0);
  const detail = useDetail(version);
  const running = useApp((s) => !!runningFor(s, build?.id));
  const gpu = useApp((s) => s.hardware?.gpus[s.hardware.primary_gpu_index]);
  const [list, setList] = useState<Library[] | null>(null);
  const load = useCallback(() => { void attempt("The libraries could not be listed", () => call<Library[]>("libraries", { buildId: build?.id ?? null })).then((l) => setList(l ?? [])); }, [build]);
  useEffect(load, [load]);
  const edits = useEdits(detail, () => setVersion((v) => v + 1));
  const options = detail?.settings.options.filter((o) => RELATED.test(`${o.key} ${o.label}`)) ?? [];
  const own = async () => {
    const o = await attempt("That file cannot be used", () => call<OwnLibrary | null>("plan_own_library", { buildId: build!.id }));
    if (!o) return;
    const { file } = o;
    const done = await review(o.plan, (
      <div className="stack">
        {file.signature.valid ? <Note tone="good">Signed by <b>{file.signature.signer}</b>.</Note> : <Note tone="warn"><b>This file is not signed, or its signature is broken.</b> Only go on if you trust where it came from. It runs inside the game.</Note>}
        <dl className="facts"><dt>Version</dt><dd>{file.version ?? "Not stated"}</dd><dt>SHA-256</dt><dd className="mono">{file.sha256}</dd></dl>
      </div>
    ));
    if (done) load();
  };
  return (
    <>
      <Head title="Upscaling" actions={<><Button icon={FilePlus2} blocked={!build ? "Choose a build first" : running && "Close the build first"} onClick={() => void own()}>Use your own DLL</Button><IconButton label="Check again" icon={RefreshCw} onClick={load} /></>}>
        Upscaling draws fewer pixels and rebuilds the rest. Frame generation adds frames between real ones, which looks smoother but adds input delay.
      </Head>
      <div className="page-body flush">
        <div className="split-main" style={{ padding: "0 24px 28px" }}>
          <section className="section">
            <div className="row between"><h2 className="plain">{build ? `What ${build.name} uses` : "Options"}</h2>{detail && options.length > 0 && <div className="row"><SaveEdits edits={edits} detail={detail} running={running} /></div>}</div>
            {!build ? <Empty title="No build chosen" actions={<Button onClick={() => go("builds")}>Open Builds</Button>}>Pick one to see its upscaling options.</Empty>
              : !detail ? <Loading>Reading options</Loading>
              : options.length ? <>{options.map((o) => <OptionRow key={`${o.section}/${o.key}`} o={o} edits={edits} />)}<div style={{ marginTop: 8 }}><Button small kind="quiet" onClick={() => { set({ find: "" }); go("builds"); }}>All options of this build</Button></div></>
              : <p className="muted">{detail.settings.reason ?? "This build lists no upscaling options."}</p>}
          </section>
          <section className="section">
            <h2>Libraries</h2>
            <p>A library only adds what the build already knows how to load. Installing one does not turn it on: pick it in the options above.</p>
            {!list ? <Loading>Checking files</Loading> : list.map((l) => <Row key={l.id} l={l} buildId={build?.id ?? null} running={running} reload={load} vendor={gpu?.vendor} />)}
          </section>
        </div>
        <aside className="inspector" aria-label="About your card">
          <h2 className="plain">Your card</h2>
          {gpu ? <>
            <p className="muted" style={{ marginBottom: 10 }}>{gpu.name}</p>
            <Support name={gpu.name} vendor={gpu.vendor} />
          </> : <p className="muted">Reading your hardware.</p>}
          {build && build.components.length > 0 && (
            <section className="section"><h2>Found beside the build</h2><dl className="facts" style={{ marginTop: 6 }}>{build.components.map((c) => <div key={c.path} style={{ display: "contents" }}><dt>{c.label}</dt><dd className="num">{c.version ?? "Version not stated"}</dd></div>)}</dl></section>
          )}
          <section className="section">
            <h2>OptiScaler</h2>
            <p>Swaps one upscaler for another in builds that lack yours. VI Tweaks does not install it: it has to be set up for each game by hand, and it works by posing as a system library, which VI Tweaks never does.</p>
            <Button small icon={ExternalLink} onClick={() => void attempt("The page did not open", () => openUrl("https://github.com/optiscaler/OptiScaler"))}>Project page</Button>
          </section>
        </aside>
      </div>
    </>
  );
}

/** What the maker says the card can do. Whether a build offers it is a separate matter. */
function Support({ name, vendor }: { name: string; vendor: string }) {
  const v = vendor.toLowerCase();
  const rtx = /RTX\s?(\d)/.exec(name);
  const gen = v === "nvidia" && rtx ? Number(/RTX\s?(\d)0[5-9]0/.exec(name)?.[1] ?? 0) : 0;
  const rows: [string, "good" | "warn", string][] = [
    ["DLSS upscaling", rtx && v === "nvidia" ? "good" : "warn", rtx && v === "nvidia" ? "Supported" : "Needs a GeForce RTX card"],
    ["DLSS Frame Generation", gen >= 4 ? "good" : "warn", gen >= 4 ? "Supported" : "NVIDIA supports it on RTX 40 and newer"],
    ["FSR upscaling", "good", "Works on any card that runs the game"],
    ["FSR frame generation", "good", "Works on any card that runs the game"],
    ["XeSS upscaling", "good", v === "intel" ? "Supported, at its best quality" : "Works, with a simpler model than on Intel cards"],
  ];
  return <ul className="stack" style={{ gap: 9 }}>{rows.map(([k, tone, text]) => <li key={k}><Tag tone={tone}><span style={{ color: "var(--text)" }}>{k}</span></Tag><p className="dim small" style={{ paddingLeft: 18 }}>{text}</p></li>)}</ul>;
}
