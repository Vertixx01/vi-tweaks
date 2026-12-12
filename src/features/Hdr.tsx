import { Monitor, MonitorCog, RefreshCw } from "lucide-react";
import { useMemo, useState } from "react";
import { call, openUrl } from "@/lib/api";
import { nitsToPq, pqToNits, tone } from "@/lib/grade";
import { useDetail, useLook } from "@/lib/look";
import { attempt, go, launchFor, runningFor, set, useApp } from "@/lib/store";
import type { Display, Hardware, Look } from "@/lib/types";
import { Button, Head, Note, Setting, Slider, Switch, Tag } from "@/ui";
import { useSize } from "@/ui/charts";
import { LiveNote, LiveState } from "./live";

const MARKS = [0.1, 1, 10, 100, 1000, 4000];
const END = nitsToPq(4000);
/** Light in and out, spaced the way the eye sees it. */
function Curve({ look, limit }: { look: Look; limit: number }) {
  const [ref, width] = useSize<HTMLDivElement>();
  const [at, setAt] = useState<number | null>(null);
  const height = 300;
  const pad = { l: 48, r: 16, t: 10, b: 36 };
  const [w, h] = [Math.max(0, width - pad.l - pad.r), height - pad.t - pad.b];
  const x = (n: number) => pad.l + (nitsToPq(n) / END) * w;
  const y = (n: number) => pad.t + h - Math.min(1, nitsToPq(n) / END) * h;
  // The white level scales everything the game sends before the curve is applied.
  const out = (n: number) => (look.hdr_custom ? tone(n * (look.hdr_paper_white / 203), look) : n);
  const line = useMemo(
    () => Array.from({ length: 161 }, (_, i) => pqToNits((i / 160) * END)).map((n, i) => `${i ? "L" : "M"}${x(n).toFixed(1)},${y(out(n)).toFixed(1)}`).join(""),
    [look, w],
  );
  const n = at === null ? null : pqToNits(at * END);
  const show = (v: number) => (v < 10 ? v.toFixed(2) : Math.round(v).toLocaleString());
  return (
    <div className="chart" ref={ref}>
      {width > 0 && (
        <svg height={height} role="img" aria-label="Brightness the game asks for against brightness sent to the display"
          onPointerMove={(e) => { const r = e.currentTarget.getBoundingClientRect(); setAt(Math.min(1, Math.max(0, (e.clientX - r.left - pad.l) / w))); }} onPointerLeave={() => setAt(null)}>
          {MARKS.map((m) => (
            <g key={m}>
              <line className="grid" x1={pad.l} x2={pad.l + w} y1={y(m)} y2={y(m)} /><line className="grid" x1={x(m)} x2={x(m)} y1={pad.t} y2={pad.t + h} />
              <text x={pad.l - 8} y={y(m) + 4} textAnchor="end">{m}</text><text x={x(m)} y={pad.t + h + 15} textAnchor="middle">{m}</text>
            </g>
          ))}
          <text x={pad.l + w / 2} y={height - 3} textAnchor="middle">nits the game asks for</text>
          {limit > 0 && limit < 4000 && <><line x1={pad.l} x2={pad.l + w} y1={y(limit)} y2={y(limit)} stroke="var(--warn)" strokeDasharray="4 4" /><text x={pad.l + 6} y={y(limit) - 6}>Your display's limit, {Math.round(limit)}</text></>}
          <line x1={pad.l} y1={pad.t + h} x2={pad.l + w} y2={pad.t} stroke="var(--line-strong)" />
          <path d={line} fill="none" stroke="var(--series-1)" strokeWidth={2} />
          {n !== null && <><line className="cross" x1={x(n)} x2={x(n)} y1={pad.t} y2={pad.t + h} /><circle cx={x(n)} cy={y(out(n))} r={4} fill="var(--series-1)" stroke="var(--bg-solid)" strokeWidth={2} /></>}
        </svg>
      )}
      {n !== null && <div className="chart-tip num" style={{ top: pad.t + h - 44, right: pad.r + 12 }}>{show(n)} nits in, <b>{show(out(n))}</b> out</div>}
    </div>
  );
}

function DisplayRow({ d }: { d: Display }) {
  return (
    <div className="setting">
      <Monitor aria-hidden style={{ width: 18, color: "var(--text-3)" }} />
      <div className="what">
        <h3 className="num">{d.name && `${d.name}, `}{d.width}×{d.height}, {d.refresh_hz} Hz</h3>
        <p className="num">{d.hdr_active
          ? `Reports up to ${Math.round(d.max_luminance_nits)} nits on a small area and ${Math.round(d.max_full_frame_nits)} on the whole screen${d.sdr_white_nits ? `. Windows shows ordinary white at ${Math.round(d.sdr_white_nits)} nits` : ""}`
          : `Shows ordinary colour, ${d.bits_per_color} bits per colour`}</p>
      </div>
      {d.hdr_active ? <Tag tone="good">HDR is on</Tag> : <Tag>HDR is off in Windows</Tag>}
    </div>
  );
}

export function Hdr() {
  const l = useLook();
  const { look, build } = l;
  const neutral = useApp((s) => s.neutral);
  const hardware = useApp((s) => s.hardware);
  const running = useApp((s) => runningFor(s, build?.id));
  const detail = useDetail();
  const [busy, setBusy] = useState(false);
  const again = async () => {
    setBusy(true);
    const h = await attempt("Your displays could not be read", () => call<Hardware>("hardware", { refresh: true }));
    if (h) set({ hardware: h });
    setBusy(false);
  };
  const lit = hardware?.displays.filter((d) => d.hdr_active) ?? [];
  // The screen this build opens on, when one is chosen and has HDR on.
  const wanted = useApp((s) => (build ? launchFor(s.config, build.id).screen?.id : undefined));
  const screen = lit.find((d) => d.id === wanted) ?? lit[0];
  const reach = Math.round(screen?.max_luminance_nits ?? 0);
  const white = screen?.sdr_white_nits ? Math.round(Math.min(500, Math.max(80, screen.sdr_white_nits))) : null;
  const peak = reach >= 400 ? Math.min(4000, Math.round(reach / 10) * 10) : null;
  const options = detail?.settings.options.filter((o) => /\bhdr|paper.?white|\bnits/i.test(`${o.key.replace(/_/g, " ")} ${o.label}`)) ?? [];
  const status = running?.status;
  const hdrOut = status?.color === "hdr10" || status?.color === "scrgb";
  const slider = (key: "hdr_paper_white" | "hdr_peak" | "hdr_rolloff" | "hdr_black", label: string, about: string, min: number, max: number, step: number) => (
    <Slider label={label} about={about} value={look[key]} neutral={neutral[key]} min={min} max={max} step={step} digits={step < 1 ? 2 : 0} disabled={!look.hdr_custom || !look.enabled}
      change={(v) => l.tryOut({ [key]: v })} commit={l.commit} />
  );
  return (
    <>
      <Head title="HDR" actions={<Button icon={RefreshCw} busy={busy} onClick={() => void again()}>Check displays</Button>}>
        HDR needs a display with HDR on in Windows, a build that sends HDR, and levels that suit your screen.
      </Head>
      <div className="page-body flush">
        <div className="split-main" style={{ padding: "0 24px 28px" }}>
          <section className="section" style={{ borderTop: 0 }}>
            <h2>Your displays</h2>
            {hardware ? hardware.displays.map((d) => <DisplayRow key={d.device_name} d={d} />) : <p>Reading your displays.</p>}
            {hardware && !lit.length && (
              <Note>HDR is off on every display. If yours supports it, turn it on in Windows first. Until then games show ordinary colour, whatever is set here.
                <div className="row"><Button small icon={MonitorCog} onClick={() => void attempt("Windows Settings did not open", () => openUrl("ms-settings:display"))}>Open display settings</Button></div>
              </Note>
            )}
          </section>
          <section className="section">
            <h2>What the build sends</h2>
            {!build ? <p>Choose a build in the title bar first.</p> : options.length ? <>
              {options.map((o) => <Setting key={`${o.section}.${o.key}`} title={o.label} about={o.about}><span className="num muted">{o.current === "default" ? "Build decides" : o.current}</span></Setting>)}
              <div style={{ marginTop: 8 }}><Button small onClick={() => { set({ find: "hdr" }); go("builds"); }}>Change in Builds</Button></div>
            </> : <p>{detail ? `${build.name} lists no HDR option, so it shows ordinary colour. VI Tweaks does not stretch an ordinary picture and call it HDR.` : "Reading the build's options."}</p>}
            {status && <div style={{ marginTop: 12 }}>{hdrOut
              ? <Note tone="good">The running game sends <b>{status.color === "hdr10" ? "HDR10" : "scRGB HDR"}</b>{status.display_peak_nits ? ` to a display that reaches ${Math.round(status.display_peak_nits)} nits` : ""}.</Note>
              : <Note>The running game sends an ordinary picture, so the levels on the right do nothing right now.</Note>}</div>}
          </section>
          <section className="section">
            <h2>What your levels do</h2>
            <p>The thin diagonal is the game's own output. The coloured line is what is sent to the display.</p>
            <Curve look={look} limit={reach} />
          </section>
        </div>
        <aside className="inspector" aria-label="HDR levels">
          <div className="stack">
            <div className="row between"><h2 className="plain">Use my levels</h2><Switch label="Use my levels" on={look.hdr_custom} change={(hdr_custom) => l.apply({ hdr_custom })} /></div>
            <p className="muted">Only used while the game sends HDR. Off keeps the build's own levels.</p>
            <div><LiveState detail={detail} /></div>
            <LiveNote detail={detail} />
            {look.hdr_custom && !look.enabled && <Note tone="warn">The whole look is switched off on the Picture page, so these are too.<div className="row"><Button small onClick={() => l.apply({ enabled: true })}>Switch it on</Button></div></Note>}
          </div>
          <section className="section" style={{ marginTop: 18 }}>
            {slider("hdr_paper_white", "White (nits)", "Brightness of ordinary white, such as paper in daylight. 203 is the broadcast reference. Go higher in a bright room.", 80, 500, 1)}
            {slider("hdr_peak", "Peak (nits)", "The brightest light to send. Match it to what your display can reach.", 400, 4000, 10)}
            {slider("hdr_rolloff", "Roll-off", "Where bright light starts to be eased in, as a share of the peak. Lower keeps more detail in very bright areas.", 0, 1, 0.01)}
            {slider("hdr_black", "Black", "Pulls raised, greyish blacks down to true black.", 0, 1, 0.01)}
            {screen && (
              <div className="stack" style={{ marginTop: 10, gap: 6 }}>
                <div><Button small blocked={!look.hdr_custom ? "Turn on your own levels first" : !peak && !white && "Windows gives no levels that can be used here"} onClick={() => l.apply({ ...(peak && { hdr_peak: peak }), ...(white && { hdr_paper_white: white }) })}>Use Windows' values</Button></div>
                <p className="dim small">{[white && `White ${white} nits, from Windows' SDR brightness slider`, peak ? `peak ${peak} nits, from ${screen.name || "the display"}` : "peak unchanged, because this display reaches less than 400 nits"].filter(Boolean).join("; ")}.{peak && " Some displays report a wrong peak. Windows' HDR Calibration app corrects it."}</p>
              </div>
            )}
          </section>
          <section className="section">
            <h2>Setting it by eye</h2>
            <ol className="stack muted" style={{ gap: 6, listStyle: "decimal", paddingLeft: 18, marginTop: 6 }}>
              <li>Start from Windows' values.</li>
              <li>In daylight, raise white until clouds look bright but not glaring.</li>
              <li>Look at the sun. If it is a flat disc, lower the roll-off.</li>
              <li>At night, raise black only if dark areas look grey.</li>
            </ol>
          </section>
        </aside>
      </div>
    </>
  );
}
