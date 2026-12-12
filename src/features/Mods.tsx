import { Bookmark, ExternalLink } from "lucide-react";
import { useMemo, useState } from "react";
import { openUrl } from "@/lib/api";
import { ago, sentence } from "@/lib/format";
import { editConfig, loadCommunity, useApp } from "@/lib/store";
import type { Mod } from "@/lib/types";
import { Button, Empty, Head, Loading, Note, SearchBox, Segments, Select, Tag } from "@/ui";
import { DataAge } from "./Community";

/** What is known about whether the project is alive. */
function health(m: Mod): { tone: "bad" | "warn" | "good" | "info"; text: string; why: string } {
  if (m.gone) return { tone: "bad", text: "Source is gone", why: "The page it links to has been removed or hidden. Copies found elsewhere cannot be trusted." };
  if (m.archived) return { tone: "warn", text: "Archived", why: "Its author stopped working on it." };
  if (m.stale) return { tone: "warn", text: "Not updated lately", why: "It may not work with newer builds." };
  if (m.pushed_at) return { tone: "good", text: `Active ${ago(m.pushed_at)}`, why: "Its source changed recently." };
  return { tone: "info", text: "Activity unknown", why: "PortWatch has no activity data for this one." };
}

type Sort = "trending" | "likes" | "updated" | "name";

export function Mods() {
  const data = useApp((s) => s.community);
  const saved = useApp((s) => s.config.saved_mods);
  const builds = useApp((s) => s.report.builds);
  const [find, setFind] = useState("");
  const [category, setCategory] = useState("all");
  const [works, setWorks] = useState("any");
  const [sort, setSort] = useState<Sort>("trending");
  const [only, setOnly] = useState<"all" | "saved">("all");
  const [open, setOpen] = useState<string | null>(null);
  const all = data?.mods?.data ?? [];
  const list = useMemo(() => {
    const words = find.toLowerCase().split(/\s+/).filter(Boolean);
    return all
      .filter((m) => words.every((w) => `${m.name} ${m.description ?? ""} ${m.author ?? ""} ${m.topics.join(" ")}`.toLowerCase().includes(w)))
      .filter((m) => category === "all" || m.category === category)
      .filter((m) => works === "any" || m.works_with.some((w) => w.build === works && (w.said_by_developer || w.yes * 2 > w.total)))
      .filter((m) => only === "all" || saved.includes(m.id))
      .sort((a, b) => sort === "name" ? a.name.localeCompare(b.name) : sort === "likes" ? b.likes - a.likes : sort === "updated" ? (b.pushed_at ?? "").localeCompare(a.pushed_at ?? "") : b.trending - a.trending || b.likes - a.likes);
  }, [all, find, category, works, sort, only, saved]);
  const m = list.find((x) => x.id === open) ?? list[0];
  const categories = [...new Set(all.map((x) => x.category))].sort();
  const mine = builds.filter((b) => b.portwatch_id);
  const keep = (id: string) => void editConfig((c) => ({ ...c, saved_mods: c.saved_mods.includes(id) ? c.saved_mods.filter((x) => x !== id) : [...c.saved_mods, id] }));
  if (!data?.mods) return <><Head title="Mods" actions={<DataAge data={data} />} />{data ? <Empty title="No mod list yet" actions={<Button onClick={() => void loadCommunity(true)}>Fetch it</Button>}>{data.problems.join(" ") || "Refresh to fetch it from PortWatch."}</Empty> : <Loading>Reading the mod list</Loading>}</>;
  return (
    <>
      <Head title="Mods" actions={<DataAge data={data} />}>Community projects listed by PortWatch. VI Tweaks shows what is known about each and opens its page. It never downloads or runs them for you.</Head>
      <div className="row wrap" style={{ padding: "0 24px 12px", gap: 10 }}>
        <div style={{ width: 240 }}><SearchBox label={`Search ${all.length} projects`} value={find} change={setFind} /></div>
        <Select label="Kind" value={category} change={setCategory} choices={[{ value: "all", label: "Every kind" }, ...categories.map((c) => ({ value: c, label: sentence(c) }))]} />
        {mine.length > 0 && <Select label="Works with" value={works} change={setWorks} choices={[{ value: "any", label: "Works with anything" }, ...[...new Map(mine.map((b) => [b.portwatch_id!, b.family_name]))].map(([value, name]) => ({ value, label: `Works with ${name}` }))]} />}
        <Select label="Order" value={sort} change={(v) => setSort(v as Sort)} choices={[{ value: "trending", label: "Trending" }, { value: "likes", label: "Most liked" }, { value: "updated", label: "Recently updated" }, { value: "name", label: "Name" }]} />
        <div className="grow" />
        <Segments label="Show" value={only} change={setOnly} choices={[{ value: "all", label: "All" }, { value: "saved", label: `Saved ${saved.length || ""}`.trim() }]} />
      </div>
      <div className="page-body flush">
        <div className="split-main" role="list">
          {list.map((x) => {
            const h = health(x);
            return (
              <button key={x.id} className="list-row" aria-pressed={x === m} onClick={() => setOpen(x.id)}>
                <div className="grow"><div className="row"><b className="clip">{x.name}</b><span className="dim small">{sentence(x.category)}</span>{saved.includes(x.id) && <Bookmark size={12} fill="currentColor" aria-label="Saved" />}</div><div className="muted small clip">{x.description ?? "No description"}</div></div>
                <div style={{ width: 150, textAlign: "right" }}><Tag tone={h.tone}>{h.text}</Tag></div>
              </button>
            );
          })}
          {!list.length && <Empty title={only === "saved" ? "Nothing saved" : "No project matches"}>{only === "saved" ? "Use Save on a project to keep it here." : "Try a shorter search or fewer filters."}</Empty>}
        </div>
        {m && (
          <aside className="inspector" aria-label={`Details for ${m.name}`}>
            <div className="stack">
              <div><h2 className="plain" style={{ fontSize: 15 }}>{m.name}</h2>{m.author && <p className="muted">by {m.author}</p>}</div>
              <p className="selectable" style={{ overflowWrap: "anywhere" }}>{m.description ?? "No description."}</p>
              <div className="row"><Button icon={ExternalLink} blocked={m.gone ? "Its source is gone" : !m.url && "No page is listed"} onClick={() => void openUrl(m.url!)}>Open its page</Button><Button icon={Bookmark} aria-pressed={saved.includes(m.id)} onClick={() => keep(m.id)}>{saved.includes(m.id) ? "Saved" : "Save"}</Button></div>
              {(health(m).tone === "bad" || health(m).tone === "warn") && <Note tone={health(m).tone}><b>{health(m).text}.</b> {health(m).why}</Note>}
              <dl className="facts">
                <dt>Newest release</dt><dd>{m.release ? `${m.release}${m.release_at ? `, ${ago(m.release_at)}` : ""}` : "None listed"}</dd>
                <dt>Licence</dt><dd>{m.licence ?? "Not stated"}</dd>
                <dt>Written in</dt><dd>{m.language ?? "Not stated"}</dd>
                <dt>Listed</dt><dd>{ago(m.listed_at)}</dd>
                <dt>Popularity</dt><dd className="num">{m.likes} likes{m.stars !== null && `, ${m.stars} GitHub stars`}</dd>
              </dl>
            </div>
            <section className="section" style={{ marginTop: 16 }}><h2>Works with</h2>
              {m.works_with.length ? <dl className="facts" style={{ marginTop: 6 }}>{m.works_with.map((w) => <div key={w.build} style={{ display: "contents" }}><dt>{w.name}</dt><dd>{[w.said_by_developer && "stated by its developer", w.total > 0 && `${w.yes} of ${w.total} players say yes`].filter(Boolean).join(", ") || "Listed, no reports"}</dd></div>)}</dl> : <p className="muted">Nobody has reported which builds it works with.</p>}
            </section>
            <p className="dim small">Check the source before running anything. A listing is not a safety check.</p>
          </aside>
        )}
      </div>
    </>
  );
}
