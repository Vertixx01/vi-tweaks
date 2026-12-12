import { useEffect, useMemo, useRef, useState } from "react";
import { fixed } from "@/lib/format";

export function useSize<E extends HTMLElement>() {
  const ref = useRef<E>(null);
  const [width, setWidth] = useState(0);
  useEffect(() => {
    if (!ref.current) return;
    const o = new ResizeObserver(([e]) => setWidth(e.contentRect.width));
    o.observe(ref.current);
    return () => o.disconnect();
  }, []);
  return [ref, width] as const;
}

/** Keeps the lowest and highest point of each slice, so a spike is never averaged away. */
export function thin(points: [number, number][], slots: number): [number, number][] {
  if (points.length <= slots * 2) return points;
  const out: [number, number][] = [];
  const size = points.length / slots;
  for (let i = 0; i < slots; i++) {
    const part = points.slice(Math.floor(i * size), Math.floor((i + 1) * size));
    if (!part.length) continue;
    let lo = part[0];
    let hi = part[0];
    for (const p of part) {
      if (p[1] < lo[1]) lo = p;
      if (p[1] > hi[1]) hi = p;
    }
    out.push(...(lo[0] <= hi[0] ? [lo, hi] : [hi, lo]));
  }
  return out;
}

export function niceTicks(max: number, want = 4): number[] {
  if (!(max > 0)) return [0, 1];
  const raw = max / want;
  const mag = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((s) => s >= raw) ?? raw;
  const out = [];
  for (let v = 0; v < max + step; v += step) out.push(Number(v.toPrecision(12)));
  return out;
}

const nearest = (points: [number, number][], t: number) => {
  let lo = 0;
  let hi = points.length - 1;
  while (lo < hi) { const mid = (lo + hi) >> 1; if (points[mid][0] < t) lo = mid + 1; else hi = mid; }
  return lo;
};
export const valueAt = (points: [number, number][], t: number): number | null => (points.length ? points[nearest(points, t)][1] : null);

export interface Series { name: string; color: string; points: [number, number][] }

/** Lines over time with a crosshair. `cursor` is shared between stacked charts so they read as one. */
/** A scale that keeps ordinary frames readable when a few are far longer. Undefined when everything fits anyway. */
export function steadyTop(values: number[]): number | undefined {
  if (values.length < 100) return undefined;
  const sorted = [...values].sort((a, b) => a - b);
  const usual = Math.max(33, sorted[Math.floor((sorted.length - 1) * 0.999)] * 1.3);
  return sorted[sorted.length - 1] > usual * 2 ? usual : undefined;
}

export function LineChart({ series, height = 150, unit, digits = 1, xMax, top, cursor, setCursor, label, xLabel }: {
  series: Series[]; height?: number; unit: string; digits?: number; xMax?: number; top?: number; cursor?: number | null;
  setCursor?: (t: number | null) => void; label: string; xLabel?: (x: number) => string;
}) {
  const [ref, width] = useSize<HTMLDivElement>();
  const [own, setOwn] = useState<number | null>(null);
  const at = cursor === undefined ? own : cursor;
  const move = setCursor ?? setOwn;
  const over = top !== undefined && series.some((s) => s.points.some((p) => p[1] > niceTicks(top).at(-1)!));
  const pad = { l: 44, r: 12, t: over ? 20 : 8, b: 20 };
  const w = Math.max(0, width - pad.l - pad.r);
  const h = height - pad.t - pad.b;
  const { endX, ticks, paths } = useMemo(() => {
    const endX = xMax ?? Math.max(1, ...series.map((s) => s.points.at(-1)?.[0] ?? 0));
    const highest = top ?? series.reduce((m, s) => s.points.reduce((n, p) => Math.max(n, p[1]), m), 0);
    const ticks = niceTicks(highest);
    const yMax = ticks[ticks.length - 1];
    const x = (t: number) => pad.l + (t / endX) * w;
    const y = (v: number) => pad.t + h - (Math.min(v, yMax) / yMax) * h;
    const paths = series.map((s) => thin(s.points, Math.max(50, Math.floor(w / 2))).map((p, i) => `${i ? "L" : "M"}${x(p[0]).toFixed(1)},${y(p[1]).toFixed(1)}`).join(""));
    return { endX, ticks, paths };
  }, [series, w, h, xMax, top, pad.t]);
  const yMax = ticks[ticks.length - 1];
  const x = (t: number) => pad.l + (t / endX) * w;
  // Peaks above the scale, tallest first, leaving out any whose label would touch a taller one's.
  const peaks = useMemo(() => {
    const kept: [number, number][] = [];
    for (const p of over ? series.flatMap((s) => s.points.filter((q) => q[1] > yMax)).sort((a, b) => b[1] - a[1]) : []) {
      if (kept.every((k) => Math.abs(k[0] - p[0]) * (w / endX) > 56)) kept.push(p);
    }
    return kept;
  }, [series, over, yMax, w, endX]);
  const near = (s: Series) => {
    if (at === null || !s.points.length || at > (s.points.at(-1)?.[0] ?? 0) + endX * 0.02) return null;
    return s.points[nearest(s.points, at)];
  };
  const xt = niceTicks(endX, Math.max(2, Math.floor(w / 110))).filter((t) => t <= endX);
  return (
    <div className="chart" ref={ref}>
      {width > 0 && (
        <svg height={height} role="img" aria-label={label} onPointerMove={(e) => {
          const box = e.currentTarget.getBoundingClientRect();
          move(Math.min(endX, Math.max(0, ((e.clientX - box.left - pad.l) / w) * endX)));
        }} onPointerLeave={() => move(null)}>
          {ticks.map((t) => <g key={t}><line className="grid" x1={pad.l} x2={pad.l + w} y1={pad.t + h - (t / yMax) * h} y2={pad.t + h - (t / yMax) * h} /><text x={pad.l - 8} y={pad.t + h - (t / yMax) * h + 4} textAnchor="end">{t}</text></g>)}
          {xt.map((t) => <text key={t} x={x(t)} y={height - 4} textAnchor={t === 0 ? "start" : "middle"}>{xLabel ? xLabel(t) : t >= 120 ? `${Math.floor(t / 60)}:${String(Math.round(t % 60)).padStart(2, "0")}` : `${t}s`}</text>)}
          {paths.map((d, i) => <path key={series[i].name} d={d} fill="none" stroke={series[i].color} strokeWidth={1.5} strokeLinejoin="round" />)}
          {peaks.map((p) => <text key={p[0]} x={Math.min(x(p[0]), pad.l + w - 24)} y={12} textAnchor="middle" style={{ fill: "var(--text)" }}>{fixed(p[1], 0)} {unit}</text>)}
          {at !== null && <line className="cross" x1={x(at)} x2={x(at)} y1={pad.t} y2={pad.t + h} />}
          {at !== null && series.map((s) => { const p = near(s); return p && <circle key={s.name} cx={x(p[0])} cy={pad.t + h - (Math.min(p[1], yMax) / yMax) * h} r={4} fill={s.color} stroke="var(--bg-solid)" strokeWidth={2} />; })}
        </svg>
      )}
      {at !== null && own !== null && (
        <div className="chart-tip" style={{ top: 4, ...(x(at) > width / 2 ? { right: width - x(at) + 10 } : { left: x(at) + 10 }) }}>
          <div className="dim num">{xLabel ? xLabel(Math.round(at)) : `${at.toFixed(1)} s`}</div>
          {series.map((s) => { const p = near(s); return <div key={s.name} className="num">{series.length > 1 && <i style={{ display: "inline-block", width: 8, height: 8, borderRadius: 2, marginRight: 6, background: s.color }} />}{series.length > 1 && `${s.name}: `}<b>{p ? fixed(p[1], digits) : "–"}</b> {unit}</div>; })}
        </div>
      )}
    </div>
  );
}

export function Legend({ series }: { series: { name: string; color: string }[] }) {
  return <div className="legend">{series.map((s) => <span key={s.name}><i style={{ background: s.color }} />{s.name}</span>)}</div>;
}

/** The last few seconds of frame times, drawn on a canvas because it changes twice a second. */
export function Trace({ frames }: { frames: number[] }) {
  const [ref, width] = useSize<HTMLDivElement>();
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = canvas.current;
    const g = c?.getContext("2d");
    if (!c || !g || !width) return;
    const ratio = window.devicePixelRatio || 1;
    c.width = width * ratio;
    c.height = 30 * ratio;
    g.scale(ratio, ratio);
    const style = getComputedStyle(c);
    if (!frames.length) {
      g.fillStyle = style.getPropertyValue("--line-strong");
      g.fillRect(0, 15, width, 1);
      return;
    }
    // 60 ms fills the strip, so a steady picture is a low even line and a hitch is a spike.
    const step = 3;
    const shown = frames.slice(-Math.floor(width / step));
    const colors = [style.getPropertyValue("--accent"), style.getPropertyValue("--warn"), style.getPropertyValue("--bad")];
    shown.forEach((ms, i) => {
      const h = Math.max(2, Math.min(1, ms / 60) * 28);
      g.fillStyle = colors[ms > 50 ? 2 : ms > 34 ? 1 : 0];
      g.globalAlpha = 0.35 + 0.65 * (i / shown.length);
      g.fillRect(width - (shown.length - i) * step, 29 - h, 2, h);
    });
  }, [frames, width]);
  return <div className="trace" ref={ref}><canvas ref={canvas} style={{ width: "100%", height: 30 }} aria-hidden /></div>;
}

export function Bar({ share, color }: { share: number; color?: string }) {
  return <div className="bar"><i style={{ width: `${Math.max(0, Math.min(1, share)) * 100}%`, background: color }} /></div>;
}
