import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** True in the real app. In a plain browser, development builds answer with labelled sample data instead. */
export const inApp = "__TAURI_INTERNALS__" in window;

type Sample = typeof import("@/dev/sample");
const sample: Promise<Sample> | null = import.meta.env.DEV && !inApp ? import("@/dev/sample") : null;

export async function call<T = void>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  if (sample) return (await sample).answer(command, args) as T;
  return invoke<T>(command, args);
}

export async function on<T>(event: string, handle: (payload: T) => void): Promise<() => void> {
  if (sample) return (await sample).listen(event, handle as (p: unknown) => void);
  return listen<T>(event, (e) => handle(e.payload));
}

export const openUrl = (url: string) => call("open_url", { url });
export const reveal = (place: string, build_id?: string) => call("reveal", { place, buildId: build_id ?? null });
