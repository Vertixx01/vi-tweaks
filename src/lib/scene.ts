/** A drawn scene to judge a look on when there is no screenshot: sky, water, skin, neon, deep shadow and a colour chart. */
export function testScene(w = 1600, h = 900): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const g = c.getContext("2d")!;
  let seed = 7;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const ramp = (x0: number, y0: number, x1: number, y1: number, stops: [number, string][]) => {
    const l = g.createLinearGradient(x0, y0, x1, y1);
    stops.forEach(([at, color]) => l.addColorStop(at, color));
    return l;
  };
  const sea = h * 0.56;

  g.fillStyle = ramp(0, 0, 0, sea, [[0, "#27406f"], [0.45, "#7b6a93"], [0.75, "#d98d73"], [1, "#f6c98c"]]);
  g.fillRect(0, 0, w, sea);
  const sun = g.createRadialGradient(w * 0.66, sea - 40, 8, w * 0.66, sea - 40, 420);
  [[0, "#fffdf2"], [0.07, "#fff0c4"], [0.12, "rgba(255,214,140,.55)"], [1, "rgba(255,180,120,0)"]].forEach(([at, color]) => sun.addColorStop(at as number, color as string));
  g.fillStyle = sun;
  g.fillRect(0, 0, w, sea);
  for (let i = 0; i < 26; i++) {
    const [x, y, r] = [random() * w, sea * (0.12 + random() * 0.6), 60 + random() * 190];
    g.fillStyle = `rgba(255,${190 + random() * 40},${175 + random() * 60},${0.05 + random() * 0.09})`;
    g.beginPath();
    g.ellipse(x, y, r, r * 0.09, 0, 0, 7);
    g.fill();
  }

  g.fillStyle = ramp(0, sea, 0, h, [[0, "#c58a74"], [0.12, "#5d6b88"], [0.6, "#1d3450"], [1, "#0d1c2e"]]);
  g.fillRect(0, sea, w, h - sea);
  for (let i = 0; i < 900; i++) {
    const depth = random() ** 1.7;
    const y = sea + depth * (h - sea);
    const near = Math.abs((random() - 0.5) * (90 + depth * 560));
    g.fillStyle = `rgba(255,${205 + random() * 40},${150 + random() * 70},${0.16 + random() * 0.4})`;
    g.fillRect(w * 0.66 + (random() < 0.5 ? -near : near), y, 8 + depth * 46, 1 + depth * 2.4);
  }

  // A skyline with lit windows on the left.
  for (let i = 0, x = -10; x < w * 0.52; i++) {
    const bw = 44 + random() * 66;
    const bh = 90 + random() * 250 * (1 - x / w);
    g.fillStyle = ramp(x, 0, x + bw, 0, [[0, "#141a29"], [1, "#2d2b3c"]]);
    g.fillRect(x, sea - bh, bw, bh + 6);
    for (let wy = sea - bh + 9; wy < sea - 10; wy += 12)
      for (let wx = x + 6; wx < x + bw - 8; wx += 10)
        if (random() > 0.62) {
          g.fillStyle = ["#ffd89a", "#ffe9c8", "#9fd0ff", "#f5a35f"][Math.floor(random() * 4)];
          g.globalAlpha = 0.35 + random() * 0.65;
          g.fillRect(wx, wy, 5, 6);
          g.globalAlpha = 1;
        }
    if (i % 4 === 1) {
      const neon = ["#ff3d8b", "#2fe3d0", "#ffb42e"][Math.floor(i / 4) % 3];
      g.shadowColor = neon;
      g.shadowBlur = 26;
      g.fillStyle = neon;
      g.fillRect(x + bw * 0.2, sea - bh * 0.72, 7, bh * 0.42);
      g.shadowBlur = 0;
    }
    x += bw + 3;
  }

  // A dark promenade with barely visible detail, for judging shadows.
  g.fillStyle = "#07090c";
  g.beginPath();
  g.moveTo(0, h * 0.8);
  g.quadraticCurveTo(w * 0.4, h * 0.74, w * 0.72, h);
  g.lineTo(0, h);
  g.fill();
  for (let i = 0; i < 60; i++) {
    const v = 10 + Math.floor(random() * 16);
    g.fillStyle = `rgb(${v},${v + 2},${v + 5})`;
    g.fillRect(random() * w * 0.4, h * (0.86 + random() * 0.12), 20 + random() * 90, 3);
  }
  const palm = (x: number, base: number, size: number) => {
    g.strokeStyle = "#0a0d10";
    g.lineWidth = size * 0.045;
    g.beginPath();
    g.moveTo(x, base);
    g.quadraticCurveTo(x + size * 0.1, base - size * 0.5, x + size * 0.04, base - size);
    g.stroke();
    for (let i = 0; i < 11; i++) {
      const a = -Math.PI * (i / 10);
      g.lineWidth = size * 0.022;
      g.beginPath();
      g.moveTo(x + size * 0.04, base - size);
      g.quadraticCurveTo(x + size * 0.04 + Math.cos(a) * size * 0.3, base - size + Math.sin(a) * size * 0.26, x + size * 0.04 + Math.cos(a) * size * 0.52, base - size + Math.sin(a) * size * 0.1 + size * 0.17);
      g.stroke();
    }
  };
  palm(w * 0.86, h * 0.98, 430);
  palm(w * 0.94, h, 330);

  // Reference patches: skin, foliage, sky, primaries, then a grey ramp.
  const chart = ["#f1cdb3", "#d9a07c", "#a76b48", "#5b3726", "#4f7a3a", "#7f9d4c", "#4a7fb8", "#c23a34", "#2f9e5b", "#2f55b5", "#e3c12f", "#b04a92"];
  const [cw, ch, cx, cy] = [38, 30, w - 12 * 38 - 28, 28];
  g.fillStyle = "rgba(0,0,0,.55)";
  g.fillRect(cx - 8, cy - 8, 12 * cw + 16, ch * 2 + 16);
  chart.forEach((color, i) => { g.fillStyle = color; g.fillRect(cx + i * cw, cy, cw, ch); });
  for (let i = 0; i < 12; i++) {
    const v = Math.round((i / 11) * 255);
    g.fillStyle = `rgb(${v},${v},${v})`;
    g.fillRect(cx + i * cw, cy + ch, cw, ch);
  }
  return c;
}
