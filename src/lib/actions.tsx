/** Things more than one page can start. */
import { call } from "./api";
import { activeBuild, attempt, confirm, get, go, runningFor, set, toast } from "./store";
import type { Build } from "./types";

/** Why the build cannot be started right now, or null. */
export function startBlocked(build: Build | null): string | null {
  const s = get();
  if (!build) return "Choose a build first";
  if (runningFor(s, build.id)) return "It is already running";
  if (!s.config.game_dir) return "Choose your game folder in Settings first";
  if (build.launch === "none") return "VI Tweaks does not know how to start this build";
  return null;
}

export async function startBuild(build = activeBuild(get())) {
  if (!build || startBlocked(build)) return;
  const r = await attempt(`${build.name} did not start`, () => call<{ pid: number; notes: string[] }>("launch", { buildId: build.id }));
  if (r) toast("good", `${build.name} is starting`, r.notes.join(" ") || undefined, { label: "Show its output", run: () => go("builds") });
}

export async function stopBuild(pid: number, name: string, ours: boolean) {
  const sure = await confirm({
    title: `Close ${name}?`,
    body: <p>The game is asked to close, as if you had pressed its close button. Progress since your last save may be lost.</p>,
    action: "Close it",
  });
  if (!sure) return;
  try {
    await call("stop", { pid, force: false });
    setTimeout(async () => {
      if (!ours || !get().live.running.some((r) => r.pid === pid)) return;
      const force = await confirm({
        title: `${name} is still running`,
        body: <p>It has not reacted yet. Ending it now is safe for your files, but anything the game had not saved is lost.</p>,
        action: "End it now",
        danger: true,
      });
      if (force) void attempt("It could not be ended", () => call("stop", { pid, force: true }));
    }, 8000);
  } catch (e) {
    if (!ours) return toast("bad", "It could not be closed", String(e));
    const force = await confirm({ title: `${name} cannot be asked to close`, body: <p>{String(e)}</p>, action: "End it now", danger: true });
    if (force) void attempt("It could not be ended", () => call("stop", { pid, force: true }));
  }
}

export async function stopRecording() {
  const id = await attempt("The recording was not saved", () => call<number | null>("record_stop"));
  if (id) {
    set({ lastRecording: id });
    toast("good", "Recording saved", undefined, { label: "Show", run: () => go("performance") });
  } else if (id === null) toast("info", "The recording was too short to keep");
}

export async function copy(text: string, what = "Copied") {
  await attempt("Nothing was copied", () => navigator.clipboard.writeText(text));
  toast("info", what);
}
