import { FolderOpen, RotateCcw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { call, reveal } from "@/lib/api";
import { ago } from "@/lib/format";
import { attempt, confirm, toast, useApp } from "@/lib/store";
import type { HistoryEntry } from "@/lib/types";
import { Button, Empty, Head, Loading, Tag } from "@/ui";

export function History() {
  const [list, setList] = useState<HistoryEntry[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const builds = useApp((s) => s.report.builds);
  const load = useCallback(() => void attempt("History could not be read", () => call<HistoryEntry[]>("history")).then((l) => setList(l ?? [])), []);
  useEffect(load, [load]);
  const undo = async (e: HistoryEntry) => {
    const changed = e.conflicts.length > 0;
    const yes = await confirm({
      title: `Undo “${e.label}”?`,
      danger: changed,
      action: changed ? "Undo and overwrite" : "Undo",
      body: changed ? (
        <div className="stack"><p>These files changed again since then. Undoing puts the older version back and drops the later changes.</p><ul>{e.conflicts.map((c) => <li key={c.path} className="mono" style={{ overflowWrap: "anywhere" }}>{c.path}: {c.reason}</li>)}</ul></div>
      ) : <p>{e.files.length === 1 ? "The file goes" : `${e.files.length} files go`} back to exactly how {e.files.length === 1 ? "it was" : "they were"}. Each one is checked afterwards.</p>,
    });
    if (!yes) return;
    setBusy(e.id);
    if (await attempt("This could not be undone", () => call("undo_change", { id: e.id, overwrite: changed }))) toast("good", "Undone", e.label);
    setBusy(null);
    load();
  };
  return (
    <>
      <Head title="History" actions={<Button icon={FolderOpen} onClick={() => void attempt("Explorer could not open it", () => reveal("app-data"))}>Open backups</Button>}>Every file VI Tweaks changed, newest first. Originals are kept until you undo.</Head>
      <div className="page-body" style={{ padding: 0, borderTop: "1px solid var(--line)" }}>
        {!list ? <Loading>Reading history</Loading> : !list.length ? <Empty title="No changes yet">When you save options or install a library, the change is listed here and can be undone.</Empty> : list.map((e) => (
          <div key={e.id} className="list-row">
            <div className="grow">
              <div className="row"><b>{e.label}</b>{e.state === "applying" && <Tag tone="bad">Was interrupted</Tag>}{e.conflicts.length > 0 && <Tag tone="warn" tip="The files were changed again by something else.">Changed since</Tag>}</div>
              <div className="muted small">{builds.find((b) => b.id === e.scope)?.name ?? "A build that is no longer here"}, {ago(e.created_at)}</div>
              <div className="dim mono selectable clip" title={e.files.map((f) => f.path).join("\n")}>{e.files[0]?.path}{e.files.length > 1 && ` and ${e.files.length - 1} more`}</div>
            </div>
            <Button icon={RotateCcw} busy={busy === e.id} blocked={e.conflicts.some((c) => c.stops) && "You have played since, and undoing would mix old and new saves. Use a backup on the Saves page instead."} onClick={() => void undo(e)}>Undo</Button>
          </div>
        ))}
      </div>
    </>
  );
}
