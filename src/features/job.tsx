/** Long work done by the Rust side, with its progress and a way to stop it. */
import { useState } from "react";
import { call } from "@/lib/api";
import { attempt, finishJob, get, set, useApp } from "@/lib/store";
import { Button, Progress } from "@/ui";

/** Runs a job so its progress bar survives visiting other pages. */
export async function runJob<T>(job: string, what: string, run: () => Promise<T>): Promise<T | undefined> {
  set({ jobs: { ...get().jobs, [job]: { job, done: 0, total: null, detail: null } } });
  try {
    return await attempt(what, run);
  } finally {
    finishJob(job);
  }
}

export function JobBar({ job, text }: { job: string; text?: (done: number, total: number | null) => string }) {
  const j = useApp((s) => s.jobs[job]);
  const [stopping, setStopping] = useState(false);
  if (!j) return null;
  return (
    <div className="stack" style={{ gap: 6 }}>
      <Progress done={j.done} total={j.total} />
      <div className="row between small muted"><span className="num clip">{text?.(j.done, j.total) ?? j.detail ?? "Working"}</span>
        <Button small busy={stopping} onClick={() => { setStopping(true); void call("cancel_job", { job }); }}>Cancel</Button></div>
    </div>
  );
}
