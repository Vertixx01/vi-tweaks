/** Turns what a build prints into rows that can be read, filtered and folded. */
export type Level = "error" | "warn" | "info" | "debug";
export interface Line {
  /** Order in the output, so it can tell rows apart. */
  at: number;
  time: Date | null;
  level: Level;
  /** The part of the build that printed it. */
  source: string;
  text: string;
  fields: [string, string][];
  raw: string;
}
export interface Row extends Line { times: number; first: Date | null }

// eslint-disable-next-line no-control-regex
const colour = /\x1b\[[0-9;?]*[A-Za-z]/g;
const traced = /^(\d{4}-\d\d-\d\dT[\d:.]+Z)\s+(TRACE|DEBUG|INFO|WARN|ERROR)\s+([\w:]+):\s?(.*)$/;
const named = /^(\S(?:\S| (?! )){0,13}?)\s{2,}(\S.*)$/;
const field = /(?:^|\s)([A-Za-z_][\w.]*)=("(?:[^"\\]|\\.)*"|Some\([^)]*\)|\[[^\]]*\]|\S+)/g;
const levels: Record<string, Level> = { TRACE: "debug", DEBUG: "debug", INFO: "info", WARN: "warn", ERROR: "error" };

const spaced = (s: string) => s.replace(/_/g, " ");
const sourceName = (path: string) => spaced(path.split("::").at(-1) ?? path);
const unquote = (v: string) => v.replace(/^Some\((.*)\)$/, "$1").replace(/^"(.*)"$/, "$1");

/** Splits the values at the end of a message from its words. A message that is mostly values keeps its opening words. */
function split(message: string): [string, [string, string][]] {
  const fields: [string, string][] = [];
  let start = -1;
  let end = 0;
  for (const m of message.matchAll(field)) {
    if (m.index === undefined) continue;
    // Words between two values mean the earlier ones were part of a sentence.
    if (start >= 0 && /[a-z]{3}/i.test(message.slice(end, m.index))) { fields.length = 0; start = -1; }
    if (start < 0) start = m.index;
    const value = m[2];
    // A Windows path may hold spaces, so it runs on to the next value.
    const rest = message.slice(m.index + m[0].length);
    const more = /^[A-Za-z]:\\/.test(value) ? rest.match(/^.*?(?=\s[A-Za-z_][\w.]*=|$)/)?.[0] ?? "" : "";
    fields.push([spaced(m[1]), unquote(value + more)]);
    end = m.index + m[0].length + more.length;
  }
  if (start < 0 || /[a-z]{3}/i.test(message.slice(end))) return [message.trim(), []];
  const text = message.slice(0, start).trim().replace(/[:;,]$/, "");
  return text ? [text, fields] : [message.trim(), []];
}

export function parse(output: string): Line[] {
  const out: Line[] = [];
  for (const part of output.split("\n")) {
    // A progress line redraws itself with carriage returns; only its last state matters.
    const raw = part.replace(colour, "").replace(/\r+$/, "").split("\r").at(-1)!.trimEnd();
    if (!raw.trim()) continue;
    const at = out.length;
    const t = raw.match(traced);
    if (t) {
      const [text, fields] = split(t[4]);
      out.push({ at, time: new Date(t[1]), level: levels[t[2]], source: sourceName(t[3]), text, fields, raw });
      continue;
    }
    const n = raw.match(named);
    const body = n?.[2] ?? raw.trim();
    const low = raw.toLowerCase();
    const level: Level = /\bpanicked at\b|\bfatal\b|^error\b|\bhost gpu failure\b/.test(low) ? "error" : /^warning\b/.test(low) ? "warn" : "info";
    out.push({ at, time: out.at(-1)?.time ?? null, level, source: n?.[1] ?? "", text: body, fields: [], raw });
  }
  return out;
}

/** What an exit code most likely means, or the plain number. Windows gives large ones as negative numbers. */
export function exitText(code: number): string {
  const known: Record<string, string> = {
    "0x887A0005": "the graphics card stopped responding", "0x887A0006": "the graphics card hung", "0x887E0003": "DirectX's own library did not fit",
    "0xC0000005": "it read or wrote memory that was not there", "0xC0000409": "it stopped itself after finding damaged memory", "0xC000013A": "it was closed from its console",
    "0xC0000135": "a library it needs is missing", "0xC000007B": "a library beside it is the wrong kind",
  };
  const hex = `0x${(code >>> 0).toString(16).toUpperCase().padStart(8, "0")}`;
  return known[hex] ? `${known[hex]} (${hex})` : Math.abs(code) > 0xffff ? `code ${hex}` : `code ${code}`;
}

const shape = (l: Line) => `${l.level}|${l.source}|${l.text.split(/\s[A-Za-z_]\w*=/)[0].replace(/\b0x[\da-f]+\b|\b[\da-f]{12,}\b|[\d.]+/gi, "#").slice(0, 70)}`;

/** Puts lines that only differ in their numbers on one row, which shows the newest and how many there were. */
export function fold(lines: Line[]): Row[] {
  const rows = new Map<string, Row>();
  for (const l of lines) {
    const key = shape(l);
    const before = rows.get(key);
    rows.delete(key);
    rows.set(key, { ...l, times: (before?.times ?? 0) + 1, first: before ? before.first : l.time });
  }
  return [...rows.values()];
}
