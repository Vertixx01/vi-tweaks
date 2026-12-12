import { Tooltip } from "radix-ui";
import { Component, useEffect, useState, type ReactNode } from "react";
import { Overview } from "@/features/Overview";
import { Builds } from "@/features/Builds";
import { Community } from "@/features/Community";
import { Picture } from "@/features/Picture";
import { Hdr } from "@/features/Hdr";
import { Optimize } from "@/features/Optimize";
import { Upscaling } from "@/features/Upscaling";
import { Shaders } from "@/features/Shaders";
import { Performance } from "@/features/Performance";
import { Mods } from "@/features/Mods";
import { History } from "@/features/History";
import { Saves } from "@/features/Saves";
import { Settings } from "@/features/Settings";
import { get, go, useApp, type Page } from "@/lib/store";
import { Button, Empty, Loading } from "@/ui";
import { Layers } from "@/ui/layers";
import { Sidebar, Strip, TitleBar } from "./frame";
import { PAGES } from "./pages";
import { Search } from "./Search";

const views: Record<Page, () => ReactNode> = {
  overview: Overview, builds: Builds, community: Community, picture: Picture, hdr: Hdr, optimize: Optimize,
  upscaling: Upscaling, shaders: Shaders, performance: Performance, saves: Saves, mods: Mods, history: History, settings: Settings,
};

/** Keeps one broken page from taking the whole window down. */
class Guard extends Component<{ children: ReactNode }, { error: string | null }> {
  state = { error: null };
  static getDerivedStateFromError(e: unknown) {
    return { error: e instanceof Error ? e.message : String(e) };
  }
  render() {
    if (this.state.error === null) return this.props.children;
    return <Empty title="This page ran into a problem" actions={<Button onClick={() => this.setState({ error: null })}>Try again</Button>}>{this.state.error}</Empty>;
  }
}

export function App() {
  const ready = useApp((s) => s.ready);
  const failed = useApp((s) => s.failed);
  const page = useApp((s) => s.page);
  const look = useApp((s) => s.config?.appearance);
  const [search, setSearch] = useState(false);

  useEffect(() => {
    if (!look) return;
    const root = document.documentElement;
    root.dataset.theme = look.theme;
    root.dataset.motion = look.reduce_motion ? "reduced" : "full";
    if (look.accent && /^#[0-9a-f]{6}$/i.test(look.accent)) root.style.setProperty("--accent", look.accent);
    else root.style.removeProperty("--accent");
  }, [look]);

  useEffect(() => {
    const keys = (e: KeyboardEvent) => {
      if (!e.ctrlKey || e.altKey || !get().ready) return;
      if (e.key.toLowerCase() === "k") { e.preventDefault(); setSearch(true); return; }
      const n = Number(e.key);
      const target = PAGES.flat()[n - 1];
      if (n >= 1 && target) { e.preventDefault(); go(target.id); }
    };
    // The browser's own menu has nothing useful to offer here, except in text fields.
    const menu = (e: MouseEvent) => { if (!(e.target as HTMLElement).closest("input, textarea, .selectable")) e.preventDefault(); };
    window.addEventListener("keydown", keys);
    window.addEventListener("contextmenu", menu);
    return () => { window.removeEventListener("keydown", keys); window.removeEventListener("contextmenu", menu); };
  }, []);

  if (failed) return <Empty title="VI Tweaks could not load" actions={<Button onClick={() => location.reload()}>Try again</Button>}>{failed}</Empty>;
  if (!ready) return <Loading>Starting</Loading>;
  const View = views[page];
  return (
    <Tooltip.Provider delayDuration={350} skipDelayDuration={150}>
      <div className={look?.compact_sidebar ? "shell compact" : "shell"}>
        <TitleBar search={() => setSearch(true)} />
        <Sidebar />
        <main className="main" id="main"><Guard key={page}><View /></Guard></main>
        <Strip />
      </div>
      <Search open={search} close={() => setSearch(false)} />
      <Layers />
    </Tooltip.Provider>
  );
}
