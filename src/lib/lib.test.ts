import { describe, expect, it } from "vitest";
import hlsl from "../../shaders/grade.hlsli?raw";
import { steadyTop, thin, niceTicks, valueAt } from "@/ui/charts";
import { ago, bytes, duration, fixed, known, percent } from "./format";
import { keyName, keyText } from "./keys";
import { exitText, fold, parse } from "./log";
import { nitsToPq, pqToNits, tone, translate } from "./grade";

describe("build output", () => {
  const e = "\x1b";
  const line = (time: string, level: string, target: string, text: string) => `${e}[2m2026-12-12T05:11:${time}Z${e}[0m ${e}[32m ${level}${e}[0m ${e}[2m${target}${e}[0m${e}[2m:${e}[0m ${text}`;
  it("loses the terminal codes and keeps level, source and words", () => {
    const [l] = parse(line("24.680929", "INFO", "larp_hle::modules::lifecycle", `title: suspending (window closed) ${e}[3mroutines${e}[0m${e}[2m=${e}[0m2`));
    expect(l).toMatchObject({ level: "info", source: "lifecycle", text: "title: suspending (window closed)", fields: [["routines", "2"]] });
    expect(l.raw).not.toContain(e);
  });
  it("reads values with spaces, quotes and paths", () => {
    const [l] = parse(line("01.0", "WARN", "a::b_c", 'made a store dir=C:\\My Files\\x y mode="auto on" size=3'));
    expect(l.fields).toEqual([["dir", "C:\\My Files\\x y"], ["mode", "auto on"], ["size", "3"]]);
    expect(l.source).toBe("b c");
  });
  it("leaves a sentence with values inside it whole", () => {
    expect(parse(line("01.0", "INFO", "a", "wave lanes min=32 max=32 (as the card says) and more"))[0].fields).toEqual([]);
  });
  it("reads the build's own plain lines, and the last state of a progress line", () => {
    expect(parse("console        Xbox Series X")[0]).toMatchObject({ source: "console", text: "Xbox Series X" });
    expect(parse("1 of 9\r2 of 9\r")[0].text).toBe("2 of 9");
    expect(parse("thread 'main' panicked at x.rs")[0].level).toBe("error");
  });
  it("explains exit codes it knows and only shows the others", () => {
    expect(exitText(-2005270523)).toBe("the graphics card stopped responding (0x887A0005)");
    expect(exitText(1)).toBe("code 1");
    expect(exitText(-1073740791)).toContain("0xC0000409");
  });
  it("folds lines that only differ in their numbers, and nothing else", () => {
    const rows = fold(parse([line("01.0", "INFO", "h", "30.0 fps, 5 draws"), line("02.0", "WARN", "h", "hitch"), line("03.0", "INFO", "h", "29.1 fps, 7 draws")].join("\n")));
    expect(rows.map((r) => [r.text, r.times])).toEqual([["hitch", 1], ["29.1 fps, 7 draws", 2]]);
  });
});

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

describe("key names", () => {
  it("uses the spelling the build accepts, and refuses the rest", () => {
    expect(keyName(27, ["ESC"])).toBe("ESC");
    expect(keyName(107, ["NUMADD"])).toBe("NUMADD");
    expect(keyName(107, ["0x6B"])).toBe("0x6B");
    expect(keyName(186, ["0xBA"])).toBe("0xBA");
    expect(keyName(91, ["A"])).toBeNull();
    expect([keyText("MOUSE2"), keyText("0xBA"), keyText("Num4"), keyText("G")]).toEqual(["Right mouse", ";", "Numpad 4", "G"]);
  });
});
