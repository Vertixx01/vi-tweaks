/** Everything that sits above the page: questions, file-change reviews and messages. */
import { CircleAlert, CircleCheck, Info, X } from "lucide-react";
import { Dialog as D } from "radix-ui";
import { useState, type ReactNode } from "react";
import { call } from "@/lib/api";
import { bytes } from "@/lib/format";
import { dismiss, set, toast, useApp } from "@/lib/store";
import type { PlanFile } from "@/lib/types";
import { Button, IconButton, Note } from ".";

export function Dialog({ title, open, close, wide, foot, children }: {
  title: string; open: boolean; close: () => void; wide?: boolean; foot?: ReactNode; children: ReactNode;
}) {
  return (
    <D.Root open={open} onOpenChange={(o) => !o && close()}>
      <D.Portal>
        <D.Overlay className="overlay" />
        <D.Content className={wide ? "dialog wide" : "dialog"} aria-describedby={undefined}>
          <D.Title>{title}</D.Title>
          <div className="body">{children}</div>
          {foot && <div className="foot">{foot}</div>}
        </D.Content>
      </D.Portal>
    </D.Root>
  );
}

function Question() {
  const ask = useApp((s) => s.ask);
  const answer = (yes: boolean) => { set({ ask: null }); ask?.resolve(yes); };
  return (
    <Dialog title={ask?.title ?? ""} open={!!ask} close={() => answer(false)}
      foot={<><Button onClick={() => answer(false)}>Cancel</Button><Button kind={ask?.danger ? "danger-solid" : "primary"} onClick={() => answer(true)}>{ask?.action}</Button></>}>
      {ask?.body}
    </Dialog>
  );
}

/** The folder every file is in, so it is named once instead of on every row. */
function commonFolder(files: PlanFile[]): string {
  if (files.length < 2) return "";
  const parts = files.map((f) => f.path.split("\\").slice(0, -1));
  let n = 0;
  while (parts.every((p) => p.length > n && p[n] === parts[0][n])) n++;
  return n > 1 ? `${parts[0].slice(0, n).join("\\")}\\` : "";
}

const verb: Record<PlanFile["action"], string> = { create: "Add", replace: "Replace", delete: "Delete", unchanged: "Keep" };

function Review() {
  const open = useApp((s) => s.plan);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const finish = (done: boolean) => { set({ plan: null }); setError(null); open?.resolve(done); };
  const cancel = () => { if (busy) return; if (open) void call("drop_plan", { token: open.plan.token }); finish(false); };
  const apply = async () => {
    if (!open) return;
    setBusy(true);
    try {
      await call("apply_plan", { token: open.plan.token });
      toast("good", ...(open.done ?? ["Done", `${open.plan.label}. You can undo this from History.`] as const));
      finish(true);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };
  const files = open?.plan.files.filter((f) => f.action !== "unchanged") ?? [];
  const folder = commonFolder(files);
  const table = (
        <table className="table">
          <tbody>
            {files.map((f) => (
              <tr key={f.path}>
                <td>{verb[f.action]}</td>
                <td className="selectable mono" style={{ overflowWrap: "anywhere" }}>{f.path.slice(folder.length)}</td>
                <td className="r dim" style={{ whiteSpace: "nowrap" }}>{f.action === "replace" ? `${bytes(f.size_before)} to ${bytes(f.size_after)}` : bytes(f.size_after ?? f.size_before)}</td>
              </tr>
            ))}
          </tbody>
        </table>
  );
  return (
    <Dialog wide title={open?.plan.label ?? ""} open={!!open} close={cancel}
      foot={error ? <Button onClick={() => finish(false)}>Close</Button> : <><Button onClick={cancel}>Cancel</Button><Button kind="primary" busy={busy} onClick={apply}>Change {files.length === 1 ? "1 file" : `${files.length} files`}</Button></>}>
      <div className="stack">
        {open?.note}
        {error ? <Note tone="bad"><b>This did not go through.</b> {error}</Note> : <p>These files will change. The originals are backed up and checked first, and you can undo it from History.</p>}
        {folder && <p className="selectable" style={{ overflowWrap: "anywhere" }}>In <span className="mono">{folder}</span></p>}
        {files.length > 10 ? <details><summary>Show all {files.length} files</summary>{table}</details> : table}
      </div>
    </Dialog>
  );
}

const icons = { good: CircleCheck, bad: CircleAlert, info: Info };
function Toasts() {
  const toasts = useApp((s) => s.toasts);
  return (
    <div className="toasts" role="status" aria-live="polite">
      {toasts.map((t) => {
        const Icon = icons[t.tone];
        return (
          <div key={t.id} className={`toast ${t.tone}`}>
            <Icon aria-hidden />
            <div className="grow">
              <b>{t.title}</b>
              {t.body && <p>{t.body}</p>}
              {t.action && <button className="link small" onClick={() => { t.action?.run(); dismiss(t.id); }}>{t.action.label}</button>}
            </div>
            <IconButton small label="Dismiss" icon={X} onClick={() => dismiss(t.id)} />
          </div>
        );
      })}
    </div>
  );
}

export const Layers = () => <><Question /><Review /><Toasts /></>;
