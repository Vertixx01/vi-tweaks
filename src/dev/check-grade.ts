/** Run in a browser during development: draws every shared case with the preview shader and compares it. */
import cases from "../../shaders/grade-cases.txt?raw";
import { Preview } from "@/lib/grade";
import type { Look } from "@/lib/types";

export function checkGrade() {
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 4;
  const preview = new Preview(canvas);
  let worst = 0;
  let count = 0;
  const bad: string[] = [];
  for (const line of cases.split(/\r?\n/)) {
    if (!line || line.startsWith("#")) continue;
    const v = line.split(" ").map(Number);
    const look: Look = {
      enabled: true, exposure: v[1], contrast: v[2], brightness: v[3], saturation: v[4], vibrance: v[5], gamma: v[6], highlights: v[7], shadows: v[8],
      temperature: v[9], tint: v[10], sharpening: 0, hdr_custom: v[14] > 0, hdr_paper_white: v[13], hdr_peak: v[14], hdr_rolloff: v[15], hdr_black: v[16],
    };
    // An 8-bit picture cannot hold the 10-bit HDR values, so only ordinary cases are drawn.
    if (v[0] !== 0) continue;
    const px = v.slice(17, 20).map((c) => Math.round(c * 255));
    preview.image(new ImageData(new Uint8ClampedArray(Array(16).fill([...px, 255]).flat()), 4, 4));
    preview.draw(look, 0, 0);
    const got = preview.pixel(1, 1);
    const off = Math.max(...got.map((c, i) => Math.abs(c - v[20 + i] * 255)));
    worst = Math.max(worst, off);
    if (off > 1.1) bad.push(`${line} -> ${got}`);
    count++;
  }
  preview.close();
  return { count, worst, bad };
}
