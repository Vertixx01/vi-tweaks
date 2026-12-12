import { describe, expect, it } from "vitest";
import hlsl from "../../shaders/grade.hlsli?raw";
import { steadyTop, thin, niceTicks, valueAt } from "@/ui/charts";
import { ago, bytes, duration, fixed, known, percent } from "./format";
import { nitsToPq, pqToNits, tone, translate } from "./grade";

describe("frame chart scale", () => {
  const frames = (...odd: number[]) => [...Array.from({ length: 5000 }, () => 8), ...odd];
  it("is not set by one very long frame", () => expect(steadyTop(frames(722))).toBeLessThan(100));
  it("is left alone when everything fits", () => expect(steadyTop(frames(40))).toBeUndefined());
});

describe("numbers", () => {
  it("never turns a missing value into a number", () => {
    for (const none of [null, undefined, NaN]) expect(fixed(none)).toBe("–");
    expect(percent(null)).toBe("–");
    expect(bytes(null)).toBe("not known");
    expect(ago(null)).toBe("unknown");
    expect(ago("not a date")).toBe("unknown");
    expect(known({ state: "unavailable", reason: "x" })).toBeNull();
  });
  it("reads well", () => {
    expect(bytes(0)).toBe("0 B");
    expect(bytes(1536)).toBe("1.5 KB");
    expect(duration(3725)).toBe("1:02:05");
    expect(ago(1000, 1000 + 3 * 3600_000)).toBe("3 hours ago");
  });
});

describe("charts", () => {
  it("keeps every spike when thinning", () => {
    const points = Array.from({ length: 20000 }, (_, i): [number, number] => [i, i === 12345 ? 90 : 16]);
    const out = thin(points, 300);
    expect(out.length).toBeLessThan(1300);
    expect(Math.max(...out.map((p) => p[1]))).toBe(90);
  });
  it("makes an axis for an empty or flat chart", () => {
    expect(niceTicks(0).at(-1)).toBeGreaterThan(0);
    expect(valueAt([], 3)).toBeNull();
    expect(valueAt([[0, 1], [2, 5]], 1.9)).toBe(5);
  });
});

describe("the picture shader", () => {
  it("translates completely", () => {
    const glsl = translate(hlsl).replace(/\/\/.*/g, "");
    expect(glsl).not.toMatch(/\b(float[234]|lerp|saturate\(|static|cbuffer|mul|VT_GRADE_DECLARED)\b/);
    expect(glsl).toContain("vec3 vt_grade(");
  });
  it("converts HDR levels both ways", () => {
    expect(nitsToPq(10000)).toBeCloseTo(1, 6);
    expect(nitsToPq(203)).toBeCloseTo(0.5807, 3);
    for (const n of [0.1, 1, 203, 1000, 4000]) expect(pqToNits(nitsToPq(n)) / n).toBeCloseTo(1, 5);
  });
  it("never sends more light than the chosen peak, and never goes backwards", () => {
    for (const look of [{ hdr_peak: 600, hdr_rolloff: 0.5, hdr_black: 0.4 }, { hdr_peak: 1000, hdr_rolloff: 1, hdr_black: 0 }, { hdr_peak: 400, hdr_rolloff: 0, hdr_black: 1 }]) {
      let before = 0;
      for (let n = 0; n <= 10000; n += 2.5) {
        const out = tone(n, look);
        expect(out).toBeLessThanOrEqual(look.hdr_peak);
        expect(out).toBeGreaterThanOrEqual(before - 1e-9);
        before = out;
      }
    }
  });
});
