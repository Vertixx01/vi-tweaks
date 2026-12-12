import { FolderOpen, Plus, RefreshCw, X } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { call, openUrl, reveal } from "@/lib/api";
import { attempt, editConfig, get, scan, set, useApp } from "@/lib/store";
import type { Check, Config } from "@/lib/types";
import { Button, Head, IconButton, Loading, Note, Segments, Setting, Switch, Tag, type Tone } from "@/ui";

const accents: [string, string | null][] = [["Theme's own", null], ["Sand", "#d6bd8a"], ["Coral", "#e79a87"], ["Violet", "#b3a4e6"], ["Sky", "#8fbfe8"], ["Moss", "#a4c48a"]];
const tones: Record<Check["state"], Tone> = { ok: "good", attention: "warn", problem: "bad", info: "info" };

function Diagnostics() {
  const [list, setList] = useState<Check[] | null>(null);
  const run = useCallback(() => { setList(null); void attempt("The checks did not finish", () => call<Check[]>("diagnostics")).then((l) => setList(l ?? [])); }, []);
  useEffect(run, [run]);
  return (
    <section className="section">
      <div className="row between"><h2 className="plain">Health check</h2><Button small icon={RefreshCw} onClick={run}>Check again</Button></div>
      {!list ? <Loading>Checking</Loading> : list.map((c) => (
        <div key={c.name} className="setting" style={{ alignItems: "baseline" }}><div style={{ width: 170 }}><Tag tone={tones[c.state]}>{c.name}</Tag></div><span className="grow muted selectable" style={{ overflowWrap: "anywhere" }}>{c.detail}</span></div>
      ))}
    </section>
  );
}

export function Settings() {
  const config = useApp((s) => s.config);
  const report = useApp((s) => s.report);
  const version = useApp((s) => s.version);
  const look = config.appearance;
  const style = (patch: Partial<typeof look>) => void editConfig((c) => ({ ...c, appearance: { ...c.appearance, ...patch } }));
  const folders = async (command: string, args = {}) => {
    const next = await attempt("The folder was not changed", () => call<Config | null>(command, args));
    if (next) set({ config: { ...get().config, search_roots: next.search_roots, game_dir: next.game_dir } });
  };
  const game = report.games.find((g) => g.game_dir === config.game_dir);
  return (
    <>
      <Head title="Settings" />
      <div className="page-body">
        <section className="section">
          <h2>Folders</h2>
          <Setting title="Game folder" about={config.game_dir ?? "Not chosen. VI Tweaks needs the folder that holds game_scarlett_master.exe to start a build."}>
            <Button icon={FolderOpen} onClick={() => void folders("choose_game_folder")}>Choose</Button>
          </Setting>
          {game?.issues.map((i) => <Note key={i.path + i.message} tone={i.severity === "error" ? "bad" : "warn"}>{i.message}</Note>)}
          <Setting title="Also search for builds in" about="VI Tweaks always checks the usual install folders. Add others here.">
            <Button icon={Plus} onClick={() => void folders("add_search_folder")}>Add a folder</Button>
          </Setting>
          {config.search_roots.map((r, i) => (
            <div key={r} className="row" style={{ padding: "4px 0" }}><span className="grow mono selectable clip">{r}</span>{report.missing_roots.includes(r) && <Tag tone="warn">Not found</Tag>}<IconButton small label="Remove" icon={X} onClick={() => void folders("remove_search_folder", { index: i })} /></div>
          ))}
          {config.search_roots.length > 0 && <Button small icon={RefreshCw} onClick={() => void scan()} style={{ marginTop: 8 }}>Scan now</Button>}
        </section>
        <section className="section">
          <h2>Appearance</h2>
          <Setting title="Theme"><Segments label="Theme" value={look.theme} change={(theme) => style({ theme })} choices={[{ value: "graphite", label: "Graphite" }, { value: "slate", label: "Slate" }, { value: "black", label: "Black" }]} /></Setting>
          <Setting title="Accent colour" about="Used for what is selected and for the main button.">
            <div className="row">
              {accents.map(([name, value]) => <button key={name} aria-label={name} title={name} aria-pressed={look.accent === value} onClick={() => style({ accent: value })}
                style={{ width: 22, height: 22, borderRadius: "50%", background: value ?? "linear-gradient(135deg, #26bbff 50%, #8fb8dc 50%)", boxShadow: look.accent === value ? "0 0 0 2px var(--bg-solid), 0 0 0 4px var(--text)" : undefined }} />)}
              <input type="color" aria-label="Any colour" title="Any colour" value={look.accent ?? "#26bbff"} onChange={(e) => style({ accent: e.target.value })} style={{ width: 30, height: 24, padding: 0, border: 0, background: "none" }} />
            </div>
          </Setting>
          <Setting title="Less movement" about="Turns off animation. Windows' own setting is followed either way."><Switch label="Less movement" on={look.reduce_motion} change={(reduce_motion) => style({ reduce_motion })} /></Setting>
        </section>
        <section className="section">
          <h2>Going online</h2>
          <Setting title="Let VI Tweaks go online" about="Contacts PortWatch for community data, GitHub once a day to see which builds have a newer version, and GitHub, NVIDIA, AMD or Intel when you ask for a download. Nothing about you or your PC is sent.">
            <Switch label="Let VI Tweaks go online" on={config.online} change={(online) => void editConfig((c) => ({ ...c, online }))} />
          </Setting>
        </section>
        <Diagnostics />
        <section className="section">
          <h2>About</h2>
          <p>VI Tweaks {version}. A tuning tool for builds you already have. It does not include, find or download the game.</p>
          <div className="row"><Button small icon={FolderOpen} onClick={() => void attempt("Explorer could not open it", () => reveal("app-data"))}>Open app folder</Button><Button small onClick={() => void openUrl("https://portwatch-vi.xyz")}>PortWatch</Button></div>
        </section>
      </div>
    </>
  );
}
