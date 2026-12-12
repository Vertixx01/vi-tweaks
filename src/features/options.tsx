/** Rows for a build's own options, and the edits made to them before saving. */
import { RotateCcw } from "lucide-react";
import { useState } from "react";
import { call } from "@/lib/api";
import { attempt, review } from "@/lib/store";
import type { Applies, BuildDetail, Option, Plan } from "@/lib/types";
import { Button, IconButton, Select, Setting, Switch, Tag, Tip } from "@/ui";

export const when: Record<Applies, string> = {
  "at-once": "Takes effect at once", "at-once-with-reload": "Takes effect after a short reload", "next-start": "Takes effect the next time you start the build", unknown: "The build does not say when this takes effect",
};
export const keyOf = (o: { section: string | null; key: string }) => `${o.section ?? ""}/${o.key}`;
const inRange = (o: Option, v: string) => !o.range || v === "" || v === "default" || (Number(v) >= o.range[0] && Number(v) <= o.range[1]);

function Control({ o, value, change }: { o: Option; value: string; change: (v: string) => void }) {
  const changed = value !== o.current;
  const set = new Set(o.values.map((v) => v.toLowerCase()));
  // Two values leave nothing to choose but on and off. With "default" there is a third state, so it stays a list.
  if (set.size === 2 && set.has("on") && set.has("off")) return <Switch label={o.label} on={value === "on"} change={(on) => change(on ? "on" : "off")} />;
  const plain = set.size === 3 && set.has("default") && set.has("on") && set.has("off");
  if (o.values.length) {
    return <Select label={o.label} value={value} changed={changed} change={change} choices={o.values.map((v) => ({ value: v, label: v === "default" ? (plain ? "Build decides" : "Default") : v }))} />;
  }
  return (
    <input className="input" style={{ width: 140, borderColor: changed ? "var(--accent)" : undefined }} aria-label={o.label} spellCheck={false} value={value}
      placeholder={o.range ? `${o.range[0]} to ${o.range[1]}` : "default"} onChange={(e) => change(e.target.value)} />
  );
}

export interface Edits { values: Record<string, string>; change: (o: Option, v: string) => void; clear: () => void; pending: Option[]; wrong: Option[]; save: (buildId: string) => Promise<void> }
export function useEdits(detail: BuildDetail | null, saved: () => void): Edits {
  const [values, setValues] = useState<Record<string, string>>({});
  const options = detail?.settings.options ?? [];
  const pending = options.filter((o) => keyOf(o) in values && values[keyOf(o)] !== o.current);
  return {
    values, pending,
    wrong: pending.filter((o) => !inRange(o, values[keyOf(o)])),
    change: (o, v) => setValues((e) => ({ ...e, [keyOf(o)]: v })),
    clear: () => setValues({}),
    save: async (buildId) => {
      const changes = pending.map((o) => ({ section: o.section, key: o.key, value: values[keyOf(o)] || "default" }));
      const label = pending.length === 1 ? `${pending[0].label}: ${changes[0].value}` : `Change ${pending.length} options`;
      const plan = await attempt("The changes were not prepared", () => call<Plan>("plan_settings", { buildId, changes, label }));
      if (plan && (await review(plan))) { setValues({}); saved(); }
    },
  };
}

export function SaveEdits({ edits, detail, running }: { edits: Edits; detail: BuildDetail; running: boolean }) {
  const n = edits.pending.length;
  return (
    <>
      {n > 0 && <Button kind="quiet" onClick={edits.clear}>Discard</Button>}
      <Button kind={n ? "primary" : "default"} onClick={() => void edits.save(detail.settings.build_id)}
        blocked={running ? "Close the build first. It rewrites this file while it runs." : !detail.settings.file ? "Start the build once first, so it creates its options file" : edits.wrong.length ? `${edits.wrong[0].label} is outside its range` : !n && "Change an option first"}>
        {n ? `Save ${n === 1 ? "1 change" : `${n} changes`}` : "Save"}
      </Button>
    </>
  );
}

export function OptionRow({ o, edits }: { o: Option; edits: Edits }) {
  const value = edits.values[keyOf(o)] ?? o.current;
  return (
    <Setting title={<Tip text={`${when[o.applies]}.${o.variable ? ` ${o.variable} overrides it.` : ""}`}><span tabIndex={0}>{o.label}</span></Tip>}
      about={<>{o.about}{o.no_effect && <> <Tag tone="warn">The project says this has no effect</Tag></>}{o.untested && <> <Tag tone="warn">Untested by the project</Tag></>}{!inRange(o, value) && <> <Tag tone="bad">Use {o.range![0]} to {o.range![1]}</Tag></>}</>}>
      <div className="row">
        {value !== "default" && <IconButton small label="Back to default" icon={RotateCcw} onClick={() => edits.change(o, "default")} />}
        <Control o={o} value={value} change={(v) => edits.change(o, v)} />
      </div>
    </Setting>
  );
}
