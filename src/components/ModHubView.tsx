import { useMemo, useState } from "react";
import { openExternal } from "../api";
import type { PortWatchSnapshot } from "../types";
import { I } from "./icons";

interface ModHubProps {
  snapshot: PortWatchSnapshot | null;
  loading: boolean;
  syncEnabled: boolean;
  onRefresh: (allowNetwork: boolean) => void;
}

export function ModHubView({ snapshot, loading, syncEnabled, onRefresh }: ModHubProps) {
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("all");
  const [buildFilter, setBuildFilter] = useState("all");
  const [hideArchived, setHideArchived] = useState(false);
  const [sortBy, setSortBy] = useState<"likes" | "stars" | "trending" | "updated">("likes");

  const categories = useMemo(() => {
    const counts = new Map<string, number>();
    for (const m of snapshot?.mods ?? []) {
      counts.set(m.category, (counts.get(m.category) ?? 0) + 1);
    }
    return ["all", ...Array.from(counts.keys()).sort()];
  }, [snapshot]);

  const buildNames = useMemo(() => {
    const set = new Set<string>();
    for (const m of snapshot?.mods ?? []) {
      for (const w of m.works) set.add(w.name || w.build);
    }
    return ["all", ...Array.from(set).sort()];
  }, [snapshot]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = (snapshot?.mods ?? []).filter((m) => {
      if (category !== "all" && m.category !== category) return false;
      if (hideArchived && (m.stale || m.gh?.archived)) return false;
      if (buildFilter !== "all" && !m.works.some((w) => (w.name || w.build) === buildFilter)) return false;
      if (!q) return true;
      return (
        m.name.toLowerCase().includes(q) ||
        (m.description ?? m.gh?.description ?? "").toLowerCase().includes(q) ||
        (m.repo ?? "").toLowerCase().includes(q)
      );
    });
    return [...list].sort((a, b) => {
      if (sortBy === "stars") return (b.gh?.stars ?? 0) - (a.gh?.stars ?? 0);
      if (sortBy === "trending") return b.trending - a.trending;
      if (sortBy === "updated") return (b.gh?.pushed_at ?? "").localeCompare(a.gh?.pushed_at ?? "");
      return b.likes - a.likes;
    });
  }, [snapshot, query, category, buildFilter, hideArchived, sortBy]);

  return (
    <div className="pane-inner">
      <header className="pane-header">
        <div>
          <h1 className="pane-title">Community Mod Hub</h1>
          <p className="pane-sub">
            Community index from PortWatch (`mods.json`). Inspect license, stars, release tag, and build compatibility manually before downloading external binaries.
          </p>
        </div>
        <div className="pane-actions">
          <button type="button" className="btn btn-sm" disabled={loading} onClick={() => onRefresh(false)}>
            Load Cache
          </button>
          <button type="button" className="btn btn-sm btn-primary" disabled={loading || !syncEnabled} onClick={() => onRefresh(true)}>
            {I.refresh({ width: 13, height: 13 })} {loading ? "Syncing..." : "Sync Mods"}
          </button>
        </div>
      </header>

      <section className="panel">
        <div className="toolbar">
          <input
            type="search"
            className="search-input"
            style={{ flex: "1 1 220px" }}
            placeholder="Search mods, shaders, HDR tools, hooks..."
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <select className="select" style={{ width: 170 }} value={buildFilter} onChange={(e) => setBuildFilter(e.target.value)}>
            {buildNames.map((bn) => <option key={bn} value={bn}>{bn === "all" ? "All builds" : bn}</option>)}
          </select>
          <select className="select" style={{ width: 150 }} value={sortBy} onChange={(e) => setSortBy(e.target.value as typeof sortBy)}>
            <option value="likes">Sort: Likes</option>
            <option value="stars">Sort: GitHub Stars</option>
            <option value="trending">Sort: Trending</option>
            <option value="updated">Sort: Last Push</option>
          </select>
          <button
            type="button"
            className={`btn btn-sm ${hideArchived ? "btn-primary" : ""}`}
            onClick={() => setHideArchived((h) => !h)}
          >
            Hide Stale / Archived
          </button>
        </div>

        <div className="sub-tabs" role="tablist" aria-label="Mod categories">
          {categories.map((cat) => (
            <button
              key={cat}
              type="button"
              role="tab"
              aria-selected={category === cat}
              className={`sub-tab ${category === cat ? "is-active" : ""}`}
              onClick={() => setCategory(cat)}
            >
              {cat}
            </button>
          ))}
        </div>

        {filtered.length === 0 ? (
          <div className="state-box">No mods match the active category/search filters.</div>
        ) : (
          <div className="rec-grid">
            {filtered.map((m) => {
              const safeUrl = m.repo && m.repo.startsWith("https://")
                ? m.repo
                : m.repo && !m.repo.includes("://")
                  ? `https://github.com/${m.repo}`
                  : null;
              return (
                <article key={m.id} className="rec-card">
                  <div className="rec-head">
                    <div>
                      <strong>{m.name}</strong>
                      <div className="mono subtle" style={{ fontSize: 11 }}>
                        {m.gh?.language ?? "Unspecified"} · {m.gh?.licence ?? "No license"} · {m.gh?.release?.tag ?? "No release"}
                      </div>
                    </div>
                    <div className="btn-row" style={{ gap: 4 }}>
                      <span className="badge badge-accent">{m.category}</span>
                      {m.gh?.archived && <span className="badge badge-danger">archived</span>}
                      {m.stale && !m.gh?.archived && <span className="badge badge-warn">stale</span>}
                    </div>
                  </div>
                  <p className="panel-sub" style={{ margin: 0 }}>
                    {m.description || m.gh?.description || "No description provided in metadata."}
                  </p>
                  <div className="btn-row" style={{ gap: 4 }}>
                    <span className="badge mono">{m.likes} likes</span>
                    {m.gh && <span className="badge mono">{m.gh.stars} stars</span>}
                    {m.works.slice(0, 3).map((w) => (
                      <span key={w.build} className={`badge ${w.dev ? "badge-ok" : ""}`}>
                        {w.name}: {w.yes}/{w.n}{w.dev ? " (dev)" : ""}
                      </span>
                    ))}
                  </div>
                  <div className="btn-row" style={{ justifyContent: "space-between", marginTop: 2 }}>
                    <span className="mono subtle" style={{ fontSize: 11 }}>
                      {m.gh?.pushed_at ? `Updated ${m.gh.pushed_at.slice(0, 10)}` : "Repo metadata unavailable"}
                    </span>
                    {safeUrl ? (
                      <button type="button" className="btn btn-sm" onClick={() => void openExternal(safeUrl)}>
                        {I.external({ width: 12, height: 12 })} Inspect Source
                      </button>
                    ) : (
                      <span className="badge">Unavailable link</span>
                    )}
                  </div>
                </article>
              );
            })}
          </div>
        )}
      </section>
    </div>
  );
}
