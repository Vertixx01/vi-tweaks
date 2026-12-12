interface LineChartProps {
  data: number[];
  label: string;
  unit?: string;
  height?: number;
  emptyText?: string;
}

/** Hand-rolled SVG line/area chart with subtle gridlines. Renders an explicit empty state when data is absent. */
export function LineChart({ data, label, unit = "", height = 124, emptyText }: LineChartProps) {
  const values = data.filter((v) => Number.isFinite(v));
  if (values.length < 2) {
    return (
      <div className="chart-box" role="img" aria-label={`${label}: no data`}>
        <div className="chart-empty">{emptyText ?? "Unavailable until telemetry is active."}</div>
      </div>
    );
  }
  const w = 560;
  const h = height;
  const pad = 8;
  const lo = Math.min(...values);
  const hi = Math.max(...values);
  const span = hi - lo || 1;
  const min = lo - span * 0.14;
  const max = hi + span * 0.14;
  const kept = values.slice(-240);
  const pts = kept.map((v, i) => {
    const x = pad + (i / Math.max(1, kept.length - 1)) * (w - pad * 2);
    const y = pad + (1 - (v - min) / (max - min)) * (h - pad * 2);
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  });
  const current = kept[kept.length - 1];
  const avg = kept.reduce((s, v) => s + v, 0) / kept.length;
  const fmt = (n: number) => (Math.abs(n) >= 100 ? n.toFixed(0) : n.toFixed(1));
  const gridY = [0.25, 0.5, 0.75].map((f) => pad + f * (h - pad * 2));

  return (
    <div className="chart-box">
      <svg viewBox={`0 0 ${w} ${h}`} className="chart-svg" role="img" aria-label={`${label} chart, current ${fmt(current)}${unit}`}>
        {gridY.map((gy) => (
          <line key={gy} x1={pad} y1={gy} x2={w - pad} y2={gy} className="chart-grid" />
        ))}
        <polygon points={`${pad},${h - pad} ${pts.join(" ")} ${w - pad},${h - pad}`} className="chart-area" />
        <polyline points={pts.join(" ")} className="chart-line" />
      </svg>
      <div className="chart-meta mono">
        <span>now {fmt(current)}{unit}</span>
        <span>avg {fmt(avg)}{unit}</span>
        <span>min {fmt(lo)}{unit}</span>
        <span>max {fmt(hi)}{unit}</span>
      </div>
    </div>
  );
}

export function ScoreBar({ value, max = 100, label }: { value: number | null; max?: number; label: string }) {
  if (value === null || !Number.isFinite(value)) {
    return (
      <div className="score-row">
        <span className="score-label">{label}</span>
        <span className="score-na">not reported</span>
      </div>
    );
  }
  const pct = Math.max(0, Math.min(100, (value / max) * 100));
  return (
    <div className="score-row">
      <span className="score-label">{label}</span>
      <span className="score-track"><span className="score-fill" style={{ width: `${pct}%` }} /></span>
      <span className="score-val mono">{value.toFixed(max <= 1 ? 2 : 1)}</span>
    </div>
  );
}

interface HdrCurveChartProps {
  tonemapType: number;
  peakNits: number;
  paperWhiteNits: number;
  shoulderStart: number;
  whiteClip: number;
}

/** Interactive SVG tone-mapping transfer plot comparing scene-linear input against output display luminance. */
export function HdrCurveChart({
  tonemapType,
  peakNits,
  paperWhiteNits,
  shoulderStart,
  whiteClip,
}: HdrCurveChartProps) {
  const w = 440;
  const h = 190;
  const padL = 42;
  const padR = 14;
  const padT = 14;
  const padB = 26;
  const iw = w - padL - padR;
  const ih = h - padT - padB;
  const maxStops = 6;
  const samples = 56;
  const clip = Math.max(1.5, whiteClip);
  const sh = Math.max(0.15, Math.min(0.95, shoulderStart));
  const peakRatio = Math.max(1.2, peakNits / Math.max(80, paperWhiteNits));

  const mapResponse = (linear: number): number => {
    const x = Math.max(0, linear);
    switch (tonemapType) {
      case 0: // Vanilla+ / simple shoulder
        return x < sh ? x : sh + (peakRatio - sh) * (1 - Math.exp(-(x - sh) / Math.max(0.4, peakRatio - sh)));
      case 1: // RenoDRT-style highlights preserve
      case 3: // DICE
        return x <= sh * peakRatio * 0.45
          ? x
          : sh * peakRatio * 0.45 + (peakRatio - sh * peakRatio * 0.45) * Math.tanh((x - sh * peakRatio * 0.45) / Math.max(0.8, clip * 0.35));
      case 2: // ACES filmic-like
        return Math.min(peakRatio, ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)) * peakRatio);
      case 4: // Reinhard Extended
        return (x * (1 + x / (clip * clip))) / (1 + x / peakRatio);
      case 5: // Neutwo
        return peakRatio * (x / Math.pow(Math.pow(x, 1.35) + Math.pow(peakRatio, 1.35), 1 / 1.35));
      default: // ExpRolloff
        return peakRatio * (1 - Math.exp(-x / Math.max(0.6, clip * 0.28)));
    }
  };

  const curvePts: string[] = [];
  const refPts: string[] = [];
  for (let i = 0; i <= samples; i++) {
    const t = i / samples;
    const stopIn = t * maxStops;
    const lin = Math.pow(2, stopIn) * 0.18;
    const yNorm = Math.min(1, mapResponse(lin) / peakRatio);
    const refNorm = Math.min(1, lin / peakRatio);
    const x = padL + t * iw;
    curvePts.push(`${x.toFixed(1)},${(padT + (1 - yNorm) * ih).toFixed(1)}`);
    refPts.push(`${x.toFixed(1)},${(padT + (1 - refNorm) * ih).toFixed(1)}`);
  }

  return (
    <div className="hdr-curve-wrap">
      <svg viewBox={`0 0 ${w} ${h}`} className="hdr-curve-svg" role="img" aria-label="HDR tone-mapping response curve">
        {[0, 0.25, 0.5, 0.75, 1].map((f) => {
          const y = padT + (1 - f) * ih;
          const nits = Math.round(f * peakNits);
          return (
            <g key={f}>
              <line x1={padL} y1={y} x2={w - padR} y2={y} className="chart-grid" />
              <text x={padL - 6} y={y + 3} textAnchor="end" className="curve-axis-label">{nits}</text>
            </g>
          );
        })}
        {[0, 2, 4, 6].map((ev) => {
          const x = padL + (ev / maxStops) * iw;
          return (
            <g key={ev}>
              <line x1={x} y1={padT} x2={x} y2={padT + ih} className="chart-grid" />
              <text x={x} y={h - 6} textAnchor="middle" className="curve-axis-label">+{ev} EV</text>
            </g>
          );
        })}
        <polyline points={refPts.join(" ")} className="curve-ref-line" />
        <polyline points={curvePts.join(" ")} className="curve-main-line" />
      </svg>
    </div>
  );
}
