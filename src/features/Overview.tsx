import { useEffect, useState, type ReactNode } from "react";
import { call } from "@/lib/api";
import { ago, duration, fixed, gb, percent } from "@/lib/format";
import { activeBuild, get, go, runningFor, scan, useApp, useBuild, type Page } from "@/lib/store";
import type { BuildDetail, HistoryEntry, RecordingInfo } from "@/lib/types";
import { Button, Empty, Head, Loading, Reading, Tag, Tip, type Tone } from "@/ui";
import { Bar } from "@/ui/charts";

interface Item { tone: Tone; title: string; body: string; page?: Page; action?: string }

/** What is ready and what needs attention, worst first. */
function useChecklist(detail: BuildDetail | null): Item[] {
  const build = useBuild();
  const config = useApp((s) => s.config);
  const report = useApp((s) => s.report);
  const hw = useApp((s) => s.hardware);
  const community = useApp((s) => s.community);
  if (!build) return [];
  const gpu = hw?.gpus[hw.primary_gpu_index];
  const entry = community?.builds?.data.find((b) => b.id === build.portwatch_id);
  const game = report.games.find((g) => g.game_dir === config.game_dir);
  const out: Item[] = [];
  if (!config.game_dir) out.push({ tone: "bad", title: "Game folder not chosen", body: "Needed to start any build.", page: "settings", action: "Choose it" });
  else if (game?.issues.length) out.push({ tone: "warn", title: "The game folder has gaps", body: game.issues.map((i) => i.message).join(" "), page: "settings", action: "Look" });
  else out.push({ tone: "good", title: "Game folder ready", body: config.game_dir });
  if (build.confidence === "low") out.push({ tone: "warn", title: "Not sure which build this is", body: "Options may be missing until you confirm it.", page: "builds", action: "Confirm" });
  if (gpu && build.vendors.length && !build.vendors.includes(gpu.vendor.toLowerCase())) out.push({ tone: "bad", title: "Made for another card", body: `${build.family_name} supports ${build.vendors.join(" and ").toUpperCase()}, and you have ${gpu.name}.` });
  if (gpu && entry?.vram_gb && gpu.dedicated_vram_mb / 1024 + 0.3 < entry.vram_gb) out.push({ tone: "warn", title: "Graphics memory is tight", body: `Testers used about ${entry.vram_gb.toFixed(1)} GB and your card has ${Math.round(gpu.dedicated_vram_mb / 1024)} GB. Expect stutter at high settings.`, page: "optimize", action: "Reduce it" });
  if (detail && detail.settings.options.length) {
    const n = detail.settings.options.filter((o) => o.current !== "default").length;
    out.push({ tone: "good", title: `${detail.settings.options.length} options available`, body: n ? `${n} changed from default.` : "All at default.", page: "builds", action: "Open" });
  }
  if (detail) out.push(detail.can.live_look
    ? { tone: "good", title: "Live picture controls available", body: detail.can.live_look === "native" ? "Built into this build." : "Through the VI Tweaks library.", page: "picture", action: "Open" }
    : { tone: "info", title: "No live picture controls", body: "This build cannot load the VI Tweaks library. Its own options still work." });
  if (build.launch === "larp" && !build.components.length) out.push({ tone: "warn", title: "No upscaling libraries beside this build", body: "DLSS, FSR and frame generation stay unavailable until you add them.", page: "upscaling", action: "Add them" });
  const order: Tone[] = ["bad", "warn", "info", "good"];
  return out.sort((a, b) => order.indexOf(a.tone) - order.indexOf(b.tone));
}

const Line = ({ name, children, share }: { name: string; children: ReactNode; share?: number | null }) => (
  <div style={{ display: "grid", gridTemplateColumns: "92px 1fr 84px", gap: 12, alignItems: "center", minHeight: 28 }}>
    <span className="muted">{name}</span>{share != null ? <Bar share={share} /> : <span />}<span style={{ textAlign: "right" }}>{children}</span>
  </div>
);

export function Overview() {
  const build = useBuild();
  const run = useApp((s) => runningFor(s, activeBuild(s)?.id));
  const scanning = useApp((s) => s.scanning);
  const hw = useApp((s) => s.hardware);
  const sensors = useApp((s) => s.sensors);
  const entry = useApp((s) => s.community?.builds?.data.find((b) => b.id === activeBuild(s)?.portwatch_id));
  const [detail, setDetail] = useState<BuildDetail | null>(null);
  const [recs, setRecs] = useState<RecordingInfo[]>([]);
  const [changes, setChanges] = useState<HistoryEntry[]>([]);
  useEffect(() => {
    setDetail(null);
    if (build) call<BuildDetail>("build_detail", { buildId: build.id }).then((d) => build.id === get().config.active_build_id && setDetail(d), () => {});
  }, [build]);
  useEffect(() => {
    call<RecordingInfo[]>("recordings").then((l) => setRecs(l.slice(0, 4)), () => {});
    call<HistoryEntry[]>("history").then((l) => setChanges(l.slice(0, 4)), () => {});
  }, []);
  const items = useChecklist(detail);
  const gpu = hw?.gpus[hw.primary_gpu_index];
  const used = sensors?.vram_used_mb.state === "known" ? sensors.vram_used_mb.value : null;
  const share = (v?: { state: string; value?: number } | null) => (v?.state === "known" ? (v.value ?? 0) / 100 : null);
  if (!build) {
    return <><Head title="Overview" /><Empty title={scanning ? "Looking for builds on this PC" : "No build yet"} actions={!scanning && <><Button kind="primary" onClick={() => void scan()}>Scan again</Button><Button onClick={() => go("builds")}>Add one yourself</Button></>}>{scanning ? "This takes a few seconds." : "VI Tweaks tunes builds you already have. It did not find one in the usual folders."}</Empty></>;
  }
  return (
    <>
      <Head title={build.name}>{run ? `Running for ${duration(run.uptime_s)}${run.fps ? ` at ${fixed(run.fps)} fps` : ""}.` : `${build.family_name}${build.version ? ` ${build.version}` : ""}, not running.`}</Head>
      <div className="page-body flush">
        <div className="split-main" style={{ padding: "0 24px 24px" }}>
          <section className="section" style={{ paddingTop: 14 }}>
            <h2>Readiness</h2>
            {!detail && <Loading>Reading the build</Loading>}
            {items.map((i) => (
              <div key={i.title} className="setting"><div className="what"><h3><Tag tone={i.tone}><span style={{ color: "var(--text)", fontSize: 13 }}>{i.title}</span></Tag></h3><p className="clip" style={{ paddingLeft: 18, whiteSpace: "normal" }}>{i.body}</p></div>{i.page && <Button small onClick={() => go(i.page!)}>{i.action}</Button>}</div>
            ))}
          </section>
          <section className="section">
            <div className="row between"><h2 className="plain">Recent recordings</h2>{recs.length > 0 && <Button small kind="quiet" onClick={() => go("performance")}>Show all</Button>}</div>
            {recs.length ? (
              <table className="table"><thead><tr><th>Name</th><th className="r">Average</th><th className="r">1% low</th><th className="r">Length</th><th className="r">When</th></tr></thead>
                <tbody>{recs.map((r) => <tr key={r.id} onClick={() => go("performance")}><td>{r.name}</td><td className="r">{fixed(r.summary.fps, 1)} fps</td><td className="r">{r.summary.low_1 ? `${fixed(r.summary.low_1, 1)} fps` : <Tip text="Too short for a reliable figure"><span>–</span></Tip>}</td><td className="r">{duration(r.summary.seconds)}</td><td className="r muted">{ago(r.started_at)}</td></tr>)}</tbody></table>
            ) : <p className="muted">None yet. Start the build, then record from the Performance page to see real frame times.</p>}
          </section>
          <section className="section">
            <div className="row between"><h2 className="plain">Recent changes</h2>{changes.length > 0 && <Button small kind="quiet" onClick={() => go("history")}>Show all</Button>}</div>
            {changes.length ? changes.map((c) => <div key={c.id} className="row between" style={{ padding: "5px 0" }}><span className="clip">{c.label}</span><span className="dim small">{ago(c.created_at)}</span></div>) : <p className="muted">VI Tweaks has not changed any files.</p>}
          </section>
        </div>
        <aside className="inspector" aria-label="This PC">
          <h2 className="plain">Right now</h2>
          <div style={{ marginTop: 6 }}>
            <Line name="Graphics" share={share(sensors?.gpu_load)}><Reading value={sensors?.gpu_load} unit="%" /></Line>
            <Line name="VRAM" share={used !== null && gpu ? used / gpu.dedicated_vram_mb : null}>{used !== null ? <span className="num">{gb(used)}</span> : <Reading value={sensors?.vram_used_mb} />}</Line>
            <Line name="Processor" share={share(sensors?.cpu_load)}><Reading value={sensors?.cpu_load} unit="%" /></Line>
            <Line name="Memory" share={sensors ? sensors.ram_used_mb / sensors.ram_total_mb : null}>{sensors ? <span className="num">{gb(sensors.ram_used_mb)}</span> : "–"}</Line>
            <Line name="Card heat"><Reading value={sensors?.gpu_temp} unit=" °C" /></Line>
            <Line name="Card power"><Reading value={sensors?.gpu_power_w} unit=" W" /></Line>
          </div>
          <section className="section" style={{ marginTop: 16 }}>
            <h2>This PC</h2>
            {hw ? (
              <dl className="facts" style={{ marginTop: 6 }}>
                <dt>Graphics</dt><dd>{gpu ? `${gpu.name}, ${Math.round(gpu.dedicated_vram_mb / 1024)} GB` : "None found"}</dd>
                <dt>Driver</dt><dd className="num">{gpu?.driver_version ?? "–"}</dd>
                <dt>Processor</dt><dd>{hw.cpu_name}</dd>
                <dt>Memory</dt><dd>{Math.round(hw.system_ram_mb / 1024)} GB</dd>
                {hw.displays.map((d) => <div key={d.device_name} style={{ display: "contents" }}><dt>Display</dt><dd className="num">{d.width} × {d.height}{d.refresh_hz > 0 && `, ${d.refresh_hz} Hz`}{d.hdr_active && ", HDR on"}</dd></div>)}
              </dl>
            ) : <Loading>Reading hardware</Loading>}
          </section>
          {entry && (
            <section className="section">
              <h2>What testers saw</h2>
              <p>{entry.reports} reports, ray tracing {entry.rt ?? "not stated"}. On their PCs, not yours.</p>
              <dl className="facts"><dt>Frame rate</dt><dd className="num">{fixed(entry.fps, 1)}</dd><dt>VRAM</dt><dd className="num">{entry.vram_gb ? `${entry.vram_gb.toFixed(1)} GB` : "–"}</dd><dt>Looks right</dt><dd className="num">{percent(entry.render)}</dd></dl>
              <Button small kind="quiet" onClick={() => go("community")} style={{ marginTop: 8, marginLeft: -9 }}>See community results</Button>
            </section>
          )}
        </aside>
      </div>
    </>
  );
}
