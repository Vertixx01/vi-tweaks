import { Dialog as D } from "radix-ui";
import { useEffect, useMemo, useState } from "react";
import { consoles, startBlocked, startBuild } from "@/lib/actions";
import { call } from "@/lib/api";
import { get, go, loadCommunity, scan, set } from "@/lib/store";
import type { BuildDetail } from "@/lib/types";
import { chooseBuild } from "./frame";
import { PAGES } from "./pages";

interface Hit { name: string; hint: string; words: string; run: () => void }

export function Search({ open, close }: { open: boolean; close: () => void }) {
  const [text, setText] = useState("");
  const [at, setAt] = useState(0);
  const [options, setOptions] = useState<Hit[]>([]);
  useEffect(() => {
    if (!open) return;
    setText("");
    setAt(0);
    const id = get().config.active_build_id;
    if (!id) return setOptions([]);
    call<BuildDetail>("build_detail", { buildId: id }).then((d) => setOptions(d.settings.options.map((o) => ({
      name: o.label, hint: "Build option", words: `${o.key} ${o.about}`, run: () => { set({ find: o.label }); go("builds"); },
    }))), () => setOptions([]));
  }, [open]);
  const hits = useMemo(() => {
    if (!open) return [];
    const s = get();
    const all: Hit[] = [
      ...PAGES.flat().map((p) => ({ name: p.name, hint: "Page", words: p.words, run: () => go(p.id) })),
      ...(startBlocked(s.report.builds.find((b) => b.id === s.config.active_build_id) ?? null) ? [] : [{ name: "Start the build", hint: "Action", words: "launch play run", run: () => void startBuild() },
        ...consoles.map((c) => ({ name: `Start as ${c.label}`, hint: "Action", words: "launch play run xbox console quick", run: () => void startBuild(undefined, c.value) }))]),
      { name: "Scan for builds", hint: "Action", words: "find detect refresh", run: () => void scan() },
      { name: "Refresh community data", hint: "Action", words: "portwatch update", run: () => void loadCommunity(true) },
      ...s.report.builds.map((b) => ({ name: b.name, hint: "Use this build", words: `${b.family_name} ${b.version ?? ""}`, run: () => chooseBuild(b.id) })),
      ...options,
    ];
    const q = text.trim().toLowerCase().split(/\s+/).filter(Boolean);
    if (!q.length) return all.slice(0, 18);
    const score = (h: Hit) => {
      const n = h.name.toLowerCase();
      if (!q.every((w) => n.includes(w) || h.words.toLowerCase().includes(w))) return 0;
      return n.startsWith(q[0]) ? 3 : q.every((w) => n.includes(w)) ? 2 : 1;
    };
    return all.map((h) => [score(h), h] as const).filter(([n]) => n).sort((a, b) => b[0] - a[0]).slice(0, 30).map(([, h]) => h);
  }, [open, text, options]);
  const run = (h?: Hit) => { if (h) { close(); h.run(); } };
  return (
    <D.Root open={open} onOpenChange={(o) => !o && close()}>
      <D.Portal>
        <D.Overlay className="overlay" />
        <D.Content className="dialog palette" aria-describedby={undefined}>
          <D.Title style={{ position: "absolute", width: 1, height: 1, overflow: "hidden", padding: 0 }}>Search</D.Title>
          <input autoFocus placeholder="Search pages, builds, options and actions" value={text} role="combobox" aria-expanded aria-controls="hits" aria-activedescendant={hits[at] && `hit-${at}`}
            onChange={(e) => { setText(e.target.value); setAt(0); }}
            onKeyDown={(e) => {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                const next = (at + (e.key === "ArrowDown" ? 1 : hits.length - 1)) % Math.max(1, hits.length);
                setAt(next);
                document.getElementById(`hit-${next}`)?.scrollIntoView({ block: "nearest" });
              } else if (e.key === "Enter") run(hits[at]);
            }} />
          <div id="hits" role="listbox">
            {hits.map((h, i) => (
              <div key={i} id={`hit-${i}`} role="option" aria-selected={i === at} className="menu-item" data-highlighted={i === at ? "" : undefined} onPointerMove={() => setAt(i)} onClick={() => run(h)}>
                <span className="grow clip">{h.name}</span><span className="dim small">{h.hint}</span>
              </div>
            ))}
            {!hits.length && <p className="muted" style={{ padding: 12 }}>Nothing matches “{text}”.</p>}
          </div>
        </D.Content>
      </D.Portal>
    </D.Root>
  );
}
