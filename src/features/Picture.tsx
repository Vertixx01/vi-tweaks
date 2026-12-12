import { Columns2, Ellipsis, ImageUp, Plus, Redo2, RotateCcw, Trash2, Undo2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { call } from "@/lib/api";
import { Preview, type Histogram } from "@/lib/grade";
import { useDetail, useLook } from "@/lib/look";
import { testScene } from "@/lib/scene";
import { attempt, confirm, editConfig, set, toast, useApp } from "@/lib/store";
import type { Config, Look, Preset } from "@/lib/types";
import { Button, Head, IconButton, Menu, Note, Segments, Slider, Switch, Tip } from "@/ui";
import { Dialog } from "@/ui/layers";
import { LiveNote, LiveState } from "./live";

type Key = Exclude<keyof Look, "enabled" | "hdr_custom">;
interface Control { key: Key; label: string; about: string; min: number; max: number; step?: number }
const GROUPS: { title: string; controls: Control[] }[] = [
  {
    title: "Light", controls: [
      { key: "exposure", label: "Exposure", about: "Overall brightness in stops. +1 doubles the light.", min: -2, max: 2 },
      { key: "contrast", label: "Contrast", about: "Spreads dark and bright apart around middle grey.", min: 0.5, max: 1.5 },
      { key: "highlights", label: "Highlights", about: "Only the bright parts. Lower it to bring back sky detail.", min: -1, max: 1 },
      { key: "shadows", label: "Shadows", about: "Only the dark parts. Raise it to see more at night.", min: -1, max: 1 },
      { key: "gamma", label: "Gamma", about: "Midtones, leaving black and white where they are.", min: 0.5, max: 2 },
      { key: "brightness", label: "Brightness", about: "Adds the same amount everywhere, which also greys out black. Exposure is usually the better choice.", min: -0.2, max: 0.2, step: 0.005 },
    ],
  },
  {
    title: "Colour", controls: [
      { key: "saturation", label: "Saturation", about: "Strength of every colour. 0 is black and white.", min: 0, max: 2 },
      { key: "vibrance", label: "Vibrance", about: "Strength of pale colours, so neon is left mostly alone.", min: -1, max: 1 },
      { key: "temperature", label: "Temperature", about: "Cooler to the left, warmer to the right.", min: -1, max: 1 },
      { key: "tint", label: "Tint", about: "Green to the left, magenta to the right.", min: -1, max: 1 },
    ],
  },
  { title: "Detail", controls: [{ key: "sharpening", label: "Sharpening", about: "Strengthens edges. This comes on top of the upscaler's own sharpening.", min: 0, max: 1 }] },
];
const KEYS = GROUPS.flatMap((g) => g.controls.map((c) => c.key));
/** Presets are about the picture, so they leave the on switch and this display's HDR levels alone. */
const picture = (l: Look) => Object.fromEntries(KEYS.map((k) => [k, l[k]])) as Pick<Look, Key>;
const alike = (a: Look, b: Look) => KEYS.every((k) => Math.abs(a[k] - b[k]) < 1e-4);

/** Kept while you visit other pages. */
let chosen: { image: ImageBitmap | HTMLCanvasElement; mine: boolean } | null = null;

function Levels({ data }: { data: Histogram | null }) {
  const [w, h] = [320, 64];
  // The tallest bars are cut, so one flat area does not flatten everything else.
  const top = data ? [...data.light].sort((a, b) => b - a)[3] * 1.15 || 1 : 1;
  const shape = (v: number[]) => `M0,${h}${v.map((n, i) => `L${((i / 63) * w).toFixed(1)},${(h - Math.min(1, n / top) * h).toFixed(1)}`).join("")}L${w},${h}Z`;
  const share = (n: number) => (n < 0.0005 ? "none" : `${(n * 100).toFixed(1)}%`);
  return (
    <figure>
      <svg viewBox={`0 0 ${w} ${h}`} width="100%" height={h} preserveAspectRatio="none" role="img" aria-label="Brightness levels of the previewed picture" style={{ background: "var(--bg-chrome)", borderRadius: 4, display: "block" }}>
        {data && <>
          <path d={shape(data.light)} fill="var(--text-3)" opacity={0.45} />
          {([["red", "#e0605a"], ["green", "#58b368"], ["blue", "#5b8fe6"]] as const).map(([k, color]) => <path key={k} d={shape(data[k])} fill="none" stroke={color} strokeWidth={1} vectorEffect="non-scaling-stroke" />)}
        </>}
      </svg>
      <figcaption className="row between small dim num" style={{ marginTop: 5 }}>
        <Tip text="Share of the preview that is solid black. Detail there is gone."><span tabIndex={0}>Solid black: {data ? share(data.dark) : "–"}</span></Tip>
        <Tip text="Share of the preview that is solid white. Detail there is gone."><span tabIndex={0}>Solid white: {data ? share(data.blown) : "–"}</span></Tip>
      </figcaption>
    </figure>
  );
}

const inside = (v: number) => Math.min(0.98, Math.max(0.02, v));

function Stage({ look, split, setSplit, image, levels }: {
  look: Look; split: number; setSplit: (v: number) => void; image: ImageBitmap | HTMLCanvasElement; levels: (h: Histogram) => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const preview = useRef<Preview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });

  useEffect(() => {
    try { preview.current = new Preview(canvas.current!); } catch (e) { setError(e instanceof Error ? e.message : String(e)); }
    return () => { preview.current = null; };
  }, []);
  useEffect(() => {
    if (!box.current) return;
    const o = new ResizeObserver(([e]) => {
      const k = Math.min(e.contentRect.width / image.width, e.contentRect.height / image.height);
      setSize({ w: Math.floor(image.width * k), h: Math.floor(image.height * k) });
    });
    o.observe(box.current);
    return () => o.disconnect();
  }, [image]);
  useEffect(() => { preview.current?.image(image); }, [image]);
  useEffect(() => {
    const c = canvas.current;
    if (!c || !preview.current || !size.w) return;
    const ratio = window.devicePixelRatio || 1;
    const [w, h] = [Math.min(image.width, Math.round(size.w * ratio)), Math.min(image.height, Math.round(size.h * ratio))];
    if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
    preview.current.draw(look, split);
    const t = setTimeout(() => preview.current && levels(preview.current.histogram(look.enabled)), 60);
    return () => clearTimeout(t);
  }, [look, split, size, image, levels]);

  const drag = (e: React.PointerEvent<HTMLElement>) => {
    const r = canvas.current!.getBoundingClientRect();
    setSplit(inside((e.clientX - r.left) / r.width));
  };
  return (
    <div ref={box} className="stage">
      {error ? <Note tone="bad">{error}</Note> : (
        <div style={{ position: "relative", width: size.w, height: size.h }}
          onPointerDown={(e) => { if (split > 0) { e.currentTarget.setPointerCapture(e.pointerId); drag(e); } }}
          onPointerMove={(e) => { if (e.currentTarget.hasPointerCapture(e.pointerId)) drag(e); }}>
          <canvas ref={canvas} style={{ width: "100%", height: "100%", display: "block", borderRadius: 4 }} role="img" aria-label="Preview of the look" />
          {split > 0 && (
            <div className="splitter" style={{ left: `${split * 100}%` }} role="slider" tabIndex={0} aria-label="Split position" aria-valuemin={2} aria-valuemax={98} aria-valuenow={Math.round(split * 100)}
              onKeyDown={(e) => { const d = { ArrowLeft: -0.02, ArrowRight: 0.02 }[e.key]; if (d) setSplit(inside(split + d)); }}>
              <i /><span className="before">Before</span><span className="after">After</span>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

function Presets({ look, apply }: { look: Look; apply: (l: Partial<Look>) => void }) {
  const presets = useApp((s) => s.config.presets);
  const neutral = useApp((s) => s.neutral);
  const [naming, setNaming] = useState<{ id: string | null; name: string } | null>(null);
  const edit = (f: (p: Preset[]) => Preset[]) => editConfig((c) => ({ ...c, presets: f(c.presets) }));
  const settings = { ...neutral, ...picture(look) };
  const finish = () => {
    const name = naming!.name.trim();
    if (!name) return;
    if (naming!.id) void edit((all) => all.map((p) => (p.id === naming!.id ? { ...p, name } : p)));
    else void edit((all) => [...all, { id: `own-${Date.now()}`, name, description: "", built_in: false, settings }]);
    setNaming(null);
  };
  const remove = async (p: Preset) => {
    if (await confirm({ title: `Delete “${p.name}”?`, body: <p>Looks already made with it stay as they are.</p>, action: "Delete", danger: true })) void edit((all) => all.filter((x) => x.id !== p.id));
  };
  const bring = async () => {
    const c = await attempt("The preset was not imported", () => call<Config | null>("import_preset"));
    if (c) { set({ config: c }); toast("good", "Preset imported"); }
  };
  const send = async () => {
    const name = presets.find((p) => alike(look, p.settings))?.name ?? "My look";
    if (await attempt("The preset was not exported", () => call<boolean>("export_preset", { preset: { id: "", name, description: "", built_in: false, settings } }))) toast("good", "Preset exported");
  };
  return (
    <section className="section">
      <div className="row between" style={{ marginBottom: 6 }}>
        <h2 className="plain">Presets</h2>
        <div className="row" style={{ gap: 2 }}>
          <IconButton small label="Save this look as a preset" icon={Plus} onClick={() => setNaming({ id: null, name: "" })} />
          <Menu items={[{ label: "Import a preset", run: () => void bring() }, { label: "Export this look", run: () => void send() }]}>
            <button className="btn quiet icon s" aria-label="More preset actions"><Ellipsis aria-hidden /></button>
          </Menu>
        </div>
      </div>
      <div className="presets">
        {presets.map((p) => (
          <div key={p.id} className="preset">
            <Tip text={p.description}><button aria-pressed={alike(look, p.settings)} onClick={() => apply(picture(p.settings))}>{p.name}</button></Tip>
            {!p.built_in && (
              <Menu items={[
                { label: "Rename", run: () => setNaming({ id: p.id, name: p.name }) },
                { label: "Replace with this look", run: () => void edit((all) => all.map((x) => (x.id === p.id ? { ...x, settings } : x))) },
                "-", { label: "Delete", icon: Trash2, danger: true, run: () => void remove(p) },
              ]}><button className="more" aria-label={`Actions for ${p.name}`}><Ellipsis aria-hidden /></button></Menu>
            )}
          </div>
        ))}
      </div>
      <Dialog title={naming?.id ? "Rename preset" : "Save as a preset"} open={!!naming} close={() => setNaming(null)}
        foot={<><Button onClick={() => setNaming(null)}>Cancel</Button><Button kind="primary" blocked={!naming?.name.trim() && "Give it a name first"} onClick={finish}>Save</Button></>}>
        <input className="input" autoFocus maxLength={60} aria-label="Name" placeholder="Name" value={naming?.name ?? ""} onChange={(e) => setNaming((n) => n && { ...n, name: e.target.value })} onKeyDown={(e) => e.key === "Enter" && finish()} />
      </Dialog>
    </section>
  );
}

export function Picture() {
  const [split, setSplit] = useState(0);
  const l = useLook(split);
  const { look, build } = l;
  const neutral = useApp((s) => s.neutral);
  const detail = useDetail();
  const [image, setImage] = useState(() => (chosen ??= { image: testScene(), mine: false }));
  const [levels, setLevels] = useState<Histogram | null>(null);
  const put = (next: typeof image) => { chosen = next; setImage(next); };
  const pick = async () => {
    const own = await attempt("That picture could not be opened", async () => {
      const bytes = await call<ArrayBuffer>("pick_image");
      if (!bytes.byteLength) return null;
      const full = await createImageBitmap(new Blob([bytes])).catch(() => { throw new Error("The file is damaged or not a picture."); });
      const k = Math.min(1, 2560 / Math.max(full.width, full.height));
      return k < 1 ? createImageBitmap(full, { resizeWidth: Math.round(full.width * k), resizeHeight: Math.round(full.height * k), resizeQuality: "high" }) : full;
    });
    if (own) put({ image: own, mine: true });
  };
  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      const at = e.target as HTMLElement;
      if (!e.ctrlKey || at.closest('textarea, input, [role="dialog"]')) return;
      const k = e.key.toLowerCase();
      if (k === "z") { e.preventDefault(); if (e.shiftKey) l.redo(); else l.undo(); }
      if (k === "y") { e.preventDefault(); l.redo(); }
    };
    window.addEventListener("keydown", keys);
    return () => window.removeEventListener("keydown", keys);
  });
  return (
    <>
      <Head title="Picture" actions={<>
        <IconButton label="Undo (Ctrl+Z)" icon={Undo2} blocked={!l.canUndo && "Nothing to undo"} onClick={l.undo} />
        <IconButton label="Redo (Ctrl+Y)" icon={Redo2} blocked={!l.canRedo && "Nothing to redo"} onClick={l.redo} />
        <Tip text="The left side shows the game's own picture, here and in the running game."><Button icon={Columns2} aria-pressed={split > 0} onClick={() => setSplit(split > 0 ? 0 : 0.5)}>Compare</Button></Tip>
      </>}>{build ? `How ${build.name} looks. Changes save as you make them.` : "Choose a build to give it a look of its own."}</Head>
      <div className="page-body flush">
        <div className="grow" style={{ display: "flex", flexDirection: "column", minHeight: 0, background: "var(--bg-chrome)" }}>
          <Stage look={look} split={split} setSplit={setSplit} image={image.image} levels={setLevels} />
          <div className="row" style={{ padding: "8px 16px", borderTop: "1px solid var(--line)", minHeight: 46 }}>
            <Segments label="Picture to preview on" value={image.mine ? "mine" : "scene"} change={(v) => (v === "mine" ? void pick() : put({ image: testScene(), mine: false }))}
              choices={[{ value: "scene", label: "Test scene" }, { value: "mine", label: "Your screenshot" }]} />
            {image.mine && <Button small kind="quiet" icon={ImageUp} onClick={() => void pick()}>Choose another</Button>}
            <div className="grow" />
            <LiveState detail={detail} />
          </div>
        </div>
        <aside className="inspector" aria-label="Look">
          <div className="stack">
            <div className="row between"><h2 className="plain">Use this look</h2><Switch label="Use this look" on={look.enabled} change={(enabled) => l.apply({ enabled })} /></div>
            <LiveNote detail={detail} />
            <Levels data={levels} />
          </div>
          <Presets look={look} apply={l.apply} />
          {GROUPS.map((g) => (
            <section key={g.title} className="section">
              <h2>{g.title}</h2>
              {g.controls.map((c) => (
                <Slider key={c.key} label={c.label} about={c.about} value={look[c.key]} neutral={neutral[c.key]} min={c.min} max={c.max} step={c.step ?? 0.01} digits={c.step ? 3 : 2}
                  disabled={!look.enabled} change={(v) => l.tryOut({ [c.key]: v })} commit={l.commit} />
              ))}
            </section>
          ))}
          <section className="section">
            <div className="row wrap">
              <Button small icon={RotateCcw} blocked={alike(look, neutral) && "Already neutral"} onClick={() => l.apply(picture(neutral))}>Reset all</Button>
              {build && <Tip text="Builds without a look of their own use this one."><Button small onClick={() => void l.share().then(() => toast("good", "Other builds now use this look"))}>Use for other builds</Button></Tip>}
              {l.own && <Tip text="Forgets this build's own look and follows the shared one."><Button small onClick={l.forget}>Follow the shared look</Button></Tip>}
            </div>
            <p className="dim small" style={{ marginTop: 10 }}>The preview uses the same calculation as the game.</p>
          </section>
        </aside>
      </div>
    </>
  );
}
