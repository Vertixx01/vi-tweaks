import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "@/app/App";
import { PAGES } from "@/app/pages";
import { reply } from "@/dev/test-setup";
import { startBlocked } from "@/lib/actions";
import { call } from "@/lib/api";
import { begin, get, go, launchFor, set } from "@/lib/store";
import type { Live } from "@/lib/types";

vi.mock("@/lib/scene", () => ({ testScene: () => Object.assign(document.createElement("canvas"), { width: 160, height: 90 }) }));

const calls = (command: string) => vi.mocked(call).mock.calls.filter(([c]) => c === command).map(([, a]) => a);
const idle: Live = { running: [], recording: null };
const running = (build_id: string): Live => ({
  running: [{ pid: 1, build_id, build_name: "Sample build A", ours: true, uptime_s: 5, linked: true, status: null, fps: 30, rendered_fps: 30, frames: [], window: null }], recording: null,
});
async function open(page: Parameters<typeof go>[0]) {
  render(<App />);
  act(() => go(page));
}

beforeEach(async () => {
  await begin();
  set({ live: idle, toasts: [], plan: null, ask: null, page: "overview", config: { ...get().config, active_build_id: "sample-a" } });
});

describe("every page", () => {
  for (const { id, name } of PAGES.flat()) {
    it(`${name} opens from the sidebar without breaking`, async () => {
      render(<App />);
      fireEvent.click(within(screen.getByRole("navigation")).getByRole("button", { name }));
      expect(get().page).toBe(id);
      await act(() => new Promise((r) => setTimeout(r, 250)));
      expect(screen.queryByText("This page ran into a problem")).toBeNull();
      expect(screen.getByRole("main").querySelector("h1")).not.toBeNull();
    });
  }
  it("still opens with no builds and no hardware at all", async () => {
    render(<App />);
    set({ report: { games: [], builds: [], scanned_roots: [], missing_roots: [] }, hardware: null, sensors: null, community: null });
    for (const { id } of PAGES.flat()) {
      act(() => go(id));
      await act(() => new Promise((r) => setTimeout(r, 80)));
      expect(screen.queryByText("This page ran into a problem"), id).toBeNull();
    }
  });
  it("can be reached with the keyboard", () => {
    render(<App />);
    fireEvent.keyDown(document.body, { key: "4", ctrlKey: true });
    expect(get().page).toBe("picture");
    fireEvent.keyDown(document.body, { key: "k", ctrlKey: true });
    expect(screen.getByRole("dialog")).toBeTruthy();
  });
});

describe("quick start", () => {
  it("starts as the chosen console and remembers it", async () => {
    render(<App />);
    await userEvent.click(screen.getByRole("button", { name: "Choose the console to start as" }));
    await userEvent.click(await screen.findByRole("menuitem", { name: /Start as Series S/ }));
    await waitFor(() => expect(calls("launch")).toHaveLength(1));
    const saved = calls("save_config").at(-1) as { config: ReturnType<typeof get>["config"] };
    expect(saved.config.launch["sample-a"].console).toBe("series-s");
    const order = vi.mocked(call).mock.calls.map(([c]) => c);
    expect(order.lastIndexOf("save_config")).toBeLessThan(order.indexOf("launch"));
    await call("stop");
    act(() => set({ live: idle }));
    expect(await screen.findByRole("button", { name: "Start as Series S" })).toBeTruthy();
    set({ config: { ...get().config, launch: {} } });
  });
  it("is not offered for a build that cannot be started", () => {
    set({ config: { ...get().config, active_build_id: "sample-c" } });
    render(<App />);
    expect(screen.queryByRole("button", { name: "Choose the console to start as" })).toBeNull();
  });
});

describe("build output", () => {
  it("shows readable rows and only warnings when asked", async () => {
    await open("builds");
    await userEvent.click(await screen.findByRole("radio", { name: "Output" }));
    const log = await screen.findByRole("log");
    expect(screen.getByText("Sample crash")).toBeTruthy();
    expect(log.textContent).not.toContain("[2m");
    await userEvent.click(screen.getByRole("radio", { name: /Warnings/ }));
    expect(within(log).getAllByRole("button")).toHaveLength(1);
  });
});

describe("controls", () => {
  const row = (label: string) => screen.getByText(label, { selector: "h3" }).closest(".setting") as HTMLElement;
  const press = async (label: string, how: () => void) => {
    await userEvent.click(within(row(label)).getByRole("button", { name: `Set a key for ${label}` }));
    how();
    await act(() => new Promise((r) => setTimeout(r, 300)));
  };
  beforeEach(async () => {
    vi.mocked(call).mockClear();
    await open("builds");
    await userEvent.click(await screen.findByRole("radio", { name: "Controls" }));
    await screen.findByText("Sample forward", { selector: "h3" });
  });
  it("binds the key, mouse button or wheel turn that is pressed", async () => {
    await press("Sample forward", () => fireEvent.keyDown(document.body, { keyCode: 27 }));
    await press("Sample forward", () => fireEvent.mouseDown(document.body, { button: 3 }));
    await press("Sample forward", () => fireEvent.wheel(document.body, { deltaY: -100 }));
    await press("Sample dive", () => fireEvent.keyDown(document.body, { keyCode: 69 }));
    await userEvent.click(screen.getByRole("button", { name: "Save 2 changes" }));
    expect(calls("plan_controls")).toEqual([{ buildId: "sample-a", changes: [{ id: "MoveUp", value: "W, Esc, Mouse4, WheelUp" }, { id: "Dive", value: "E" }] }]);
  });
  it("refuses keys the build does not know, and says which actions share one", async () => {
    await press("Sample forward", () => fireEvent.keyDown(document.body, { keyCode: 90 }));
    expect(screen.getByText("This build cannot use that key")).toBeTruthy();
    await press("Sample dive", () => fireEvent.keyDown(document.body, { keyCode: 87 }));
    expect(within(row("Sample dive")).getByText(/Shares a key with Sample forward/)).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Remove W from Sample forward" }));
    expect(within(row("Sample forward")).getByText("No key")).toBeTruthy();
  });
  it("does not save a speed outside the range", async () => {
    const box = screen.getByRole("textbox", { name: "Sample speed" });
    await userEvent.clear(box);
    await userEvent.type(box, "9");
    await userEvent.click(screen.getByRole("button", { name: "Save 1 change" }));
    expect(calls("plan_controls")).toHaveLength(0);
  });
});

describe("installed mods", () => {
  it("are switched through the review dialog, and say who else reads the folder", async () => {
    await open("mods");
    await userEvent.click(await screen.findByRole("radio", { name: "On this PC" }));
    expect(await screen.findByText(/Sample build B reads the same folder/)).toBeTruthy();
    await userEvent.click(screen.getByRole("switch", { name: "SampleMenu.asi" }));
    expect(await screen.findByRole("dialog")).toBeTruthy();
    expect(calls("plan_mod")).toEqual([{ buildId: "sample-a", file: "SampleMenu.asi", on: true }]);
    expect(calls("apply_plan")).toHaveLength(0);
  });
  it("cannot be switched while a game runs", async () => {
    set({ live: running("sample-a") });
    await open("mods");
    await userEvent.click(await screen.findByRole("radio", { name: "On this PC" }));
    expect((await screen.findByRole("switch", { name: "SampleHost.dll" })).hasAttribute("disabled")).toBe(true);
  });
});

describe("newer versions", () => {
  it("are pointed out only on the build that has one, and only link to it", async () => {
    await open("builds");
    expect(await screen.findByText("Sample project v9.9.9")).toBeTruthy();
    expect(screen.getAllByText(/newer version out/)).toHaveLength(1);
    expect(screen.getByRole("button", { name: "Open its page" })).toBeTruthy();
    act(() => set({ config: { ...get().config, active_build_id: "sample-b" } }));
    expect(screen.queryByText("Open its page")).toBeNull();
  });
});

describe("screens", () => {
  it("keeps naming a chosen screen that is no longer connected", async () => {
    set({ config: { ...get().config, launch: { "sample-a": { ...launchFor(get().config, "sample-a"), screen: { id: "gone", name: "Old screen" } } } } });
    await open("builds");
    await userEvent.click(await screen.findByRole("radio", { name: "Starting" }));
    expect((await screen.findByRole("combobox", { name: "Screen to open on" })).textContent).toBe("Old screen (not connected)");
  });
  it("fills in both HDR levels from Windows", async () => {
    set({ config: { ...get().config, looks: { "sample-a": { ...get().neutral, hdr_custom: true } } } });
    await open("hdr");
    await userEvent.click(await screen.findByRole("button", { name: "Use Windows' values" }));
    await waitFor(() => expect(calls("save_look")).toMatchObject([{ buildId: "sample-a", look: { hdr_peak: 620, hdr_paper_white: 240 } }]));
  });
});

describe("performance display", () => {
  it("is off until chosen, and remembered for the build", async () => {
    await open("builds");
    await userEvent.click(await screen.findByRole("radio", { name: "Starting" }));
    const group = await screen.findByRole("radiogroup", { name: "Performance display" });
    expect(within(group).getByRole("radio", { name: "Off" }).getAttribute("aria-checked")).toBe("true");
    await userEvent.click(within(group).getByRole("radio", { name: "Full" }));
    await waitFor(() => expect(get().config.launch["sample-a"].perf_overlay).toBe("full"));
  });
  it("configures live HUD with FPS, FG FPS, ms, and Frames directly under vi-tweaks build", async () => {
    await open("builds");
    const hudSwitch = await screen.findByRole("switch", { name: "Live performance HUD" });
    expect(hudSwitch.getAttribute("aria-checked")).toBe("false");
    await userEvent.click(hudSwitch);
    await waitFor(() => expect(get().config.launch["sample-a"].perf_hud?.enabled).toBe(true));
    const metricsGroup = screen.getByRole("group", { name: "Performance HUD metrics" });
    expect((within(metricsGroup).getByRole("checkbox", { name: "FPS" }) as HTMLInputElement).checked).toBe(true);
    expect((within(metricsGroup).getByRole("checkbox", { name: "FG FPS" }) as HTMLInputElement).checked).toBe(true);
    expect((within(metricsGroup).getByRole("checkbox", { name: "ms" }) as HTMLInputElement).checked).toBe(true);
    expect((within(metricsGroup).getByRole("checkbox", { name: "Frames" }) as HTMLInputElement).checked).toBe(true);
    await userEvent.click(within(metricsGroup).getByRole("checkbox", { name: "Frames" }));
    await waitFor(() => expect(get().config.launch["sample-a"].perf_hud?.frames).toBe(false));
  });
});

describe("github vi-tweaks-build setup", () => {
  it("inspects prerequisites and installs vi-tweaks build from GitHub", async () => {
    await open("builds");
    await userEvent.click(screen.getByRole("button", { name: "Get vi-tweaks build" }));
    const dialog = await screen.findByRole("dialog");
    expect(await within(dialog).findByText("GitHub source build")).toBeTruthy();
    await userEvent.click(within(dialog).getByRole("button", { name: "Download and set up" }));
    await waitFor(() => expect(calls("install_vi_tweaks_build")).toHaveLength(1));
  });
});

describe("starting up", () => {
  it("says why when the app cannot load", async () => {
    reply("start", () => { throw "The settings file is locked."; });
    await begin();
    render(<App />);
    expect(screen.getByText("The settings file is locked.")).toBeTruthy();
    set({ failed: null });
  });
  it("explains what stops a build from starting", () => {
    const [a, , unknown] = get().report.builds;
    expect(startBlocked(null)).toBe("Choose a build first");
    expect(startBlocked(unknown)).toContain("does not know how to start");
    expect(startBlocked(a)).toBeNull();
    set({ live: running("sample-a") });
    expect(startBlocked(a)).toBe("It is already running");
    set({ live: idle, config: { ...get().config, game_dir: null } });
    expect(startBlocked(a)).toContain("game folder");
  });
});

describe("changing a build's files", () => {
  async function edit() {
    await open("builds");
    const search = await screen.findByPlaceholderText(/Search 8 options/);
    await userEvent.type(search, "render scale");
    const field = await screen.findByRole("textbox", { name: "Render scale" });
    await userEvent.clear(field);
    return field;
  }
  it("shows the files first and changes nothing when cancelled", async () => {
    await userEvent.type(await edit(), "80");
    await userEvent.click(screen.getByRole("button", { name: "Save 1 change" }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText(/settings\.ini/)).toBeTruthy();
    expect(calls("apply_plan")).toHaveLength(0);
    await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(calls("apply_plan")).toHaveLength(0);
    expect(calls("drop_plan")).toHaveLength(1);
  });
  it("reports a failed change as failed", async () => {
    reply("apply_plan", () => { throw "The file changed while you were looking at it."; });
    await userEvent.type(await edit(), "80");
    await userEvent.click(screen.getByRole("button", { name: "Save 1 change" }));
    await userEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Change 1 file" }));
    expect(await screen.findByText(/The file changed while you were looking/)).toBeTruthy();
    expect(get().toasts.some((t) => t.tone === "good")).toBe(false);
  });
  it("does not save a value outside its range", async () => {
    await userEvent.type(await edit(), "500");
    expect(screen.getByText("Use 33 to 100")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Save 1 change" }));
    expect(calls("plan_settings")).toHaveLength(0);
  });
  it("does not save while the build is running", async () => {
    await userEvent.type(await edit(), "80");
    act(() => set({ live: running("sample-a") }));
    await userEvent.click(screen.getByRole("button", { name: "Save 1 change" }));
    expect(calls("plan_settings")).toHaveLength(0);
  });
});

describe("shaders", () => {
  it("asks before clearing and says a backup is kept", async () => {
    await open("shaders");
    await userEvent.click(await screen.findByRole("checkbox", { name: "Compiled pipelines" }));
    await userEvent.click(screen.getByRole("button", { name: "Clear" }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText(/moved into a backup, not deleted/)).toBeTruthy();
    expect(calls("cache_clear")).toHaveLength(0);
    await userEvent.click(within(dialog).getByRole("button", { name: "Clear" }));
    expect(calls("cache_clear")).toEqual([{ buildId: "sample-a", parts: ["pipelines"] }]);
  });
  it("leaves the cache alone while the build runs", async () => {
    await open("shaders");
    await userEvent.click(await screen.findByRole("checkbox", { name: "Compiled pipelines" }));
    act(() => set({ live: running("sample-a") }));
    await userEvent.click(screen.getByRole("button", { name: "Clear" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });
  it("changes the driver's shader memory only to another size and after asking", async () => {
    await open("shaders");
    const part = (await screen.findByText("Driver shader memory", { selector: "h2" })).closest("section") as HTMLElement;
    expect(within(part).getByText("sample.exe").nextElementSibling?.textContent).toBe("1 GB");
    await userEvent.click(within(part).getByRole("radio", { name: "1 GB" }));
    await userEvent.click(within(part).getByRole("button", { name: "Set" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    await userEvent.click(within(part).getByRole("radio", { name: "2 GB" }));
    await userEvent.click(within(part).getByRole("button", { name: "Set" }));
    expect(calls("raise_shader_heap")).toHaveLength(0);
    await userEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Continue" }));
    expect(calls("raise_shader_heap")).toEqual([{ buildId: "sample-a", mb: 2048 }]);
  });
  it("says so when there is no cache yet", async () => {
    reply("cache_info", () => { throw "No shader cache was found for this build. Start it once first."; });
    await open("shaders");
    expect(await screen.findByText(/No shader cache was found/)).toBeTruthy();
  });
  it("offers the ported VI Tweaks HLSL shader pack", async () => {
    await open("shaders");
    expect(await screen.findByText("VI Tweaks shader pack")).toBeTruthy();
    expect(screen.getByText("94 HLSL")).toBeTruthy();
  });
});

describe("saves", () => {
  it("copies from another build only after the review, and says what is kept", async () => {
    await open("saves");
    const row = (await screen.findByText("Sample build B", { selector: "h3" })).closest(".setting") as HTMLElement;
    await userEvent.click(within(row).getByRole("button", { name: "Use here" }));
    const dialog = await screen.findByRole("dialog");
    expect(calls("plan_saves")).toEqual([{ buildId: "sample-a", from: { kind: "build", id: "sample-b" } }]);
    expect(within(dialog).getByText(/is backed up first/)).toBeTruthy();
    expect(within(dialog).getByText("Sample warning.")).toBeTruthy();
    expect(calls("apply_plan")).toHaveLength(0);
    await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(calls("apply_plan")).toHaveLength(0);
  });
  it("replaces nothing while either build runs", async () => {
    set({ live: running("sample-b") });
    await open("saves");
    const row = (await screen.findByText("Sample build B", { selector: "h3" })).closest(".setting") as HTMLElement;
    await userEvent.click(within(row).getByRole("button", { name: "Use here" }));
    expect(calls("plan_saves")).toHaveLength(0);
  });
  it("says when a name could not be read, and asks before deleting a backup", async () => {
    await open("saves");
    expect(await screen.findByText("Name could not be read")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Delete" }));
    expect(calls("delete_save_backup")).toHaveLength(0);
    await userEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Delete" }));
    expect(calls("delete_save_backup")).toHaveLength(1);
  });
  it("explains a build without a saves folder", async () => {
    set({ config: { ...get().config, active_build_id: "sample-c" } });
    await open("saves");
    expect(await screen.findByText(/Start it once first/)).toBeTruthy();
  });
});

describe("recordings", () => {
  async function compare(index: number) {
    await open("performance");
    await userEvent.click(await screen.findByRole("radio", { name: "Compare two" }));
    await userEvent.click(within(screen.getByRole("list", { name: "Recordings" })).getAllByRole("button")[index]);
  }
  it("gives no verdict when the conditions differ", async () => {
    await compare(2);
    expect(await screen.findByText(/One thing was different/)).toBeTruthy();
    expect(screen.queryByText(/^ ?(better|worse)$/)).toBeNull();
  });
  it("judges runs made with the same setup", async () => {
    await compare(1);
    expect(await screen.findByText(/Recorded with the same setup/)).toBeTruthy();
    expect((await screen.findAllByText(/better/)).length).toBeGreaterThan(0);
  });
  it("starts only one recording when pressed twice", async () => {
    let finish = (_: unknown) => {};
    reply("record_start", () => new Promise((r) => { finish = r; }));
    set({ live: running("sample-a") });
    await open("performance");
    const before = calls("record_start").length;
    const button = await screen.findByRole("button", { name: "Record" });
    fireEvent.click(button);
    fireEvent.click(button);
    expect(calls("record_start").length - before).toBe(1);
    await act(async () => finish({ needs: null }));
  });
  it("asks before fetching PresentMon, and does not when told no", async () => {
    reply("record_start", () => ({ needs: "presentmon" }));
    set({ live: running("sample-a") });
    await open("performance");
    await userEvent.click(await screen.findByRole("button", { name: "Record" }));
    await userEvent.click(within(await screen.findByRole("dialog")).getByRole("button", { name: "Cancel" }));
    expect(calls("install_presentmon")).toHaveLength(0);
  });
});

describe("looks", () => {
  it("steps back and forward through changes", async () => {
    await open("picture");
    const exposure = () => get().config.looks["sample-a"]?.exposure ?? 0;
    const field = screen.getByRole("textbox", { name: "Exposure" });
    await userEvent.click(field);
    await userEvent.clear(field);
    await userEvent.type(field, "0.5{Enter}");
    await waitFor(() => expect(exposure()).toBe(0.5));
    fireEvent.keyDown(document.body, { key: "z", ctrlKey: true });
    await waitFor(() => expect(exposure()).toBe(0));
    fireEvent.keyDown(document.body, { key: "y", ctrlKey: true });
    await waitFor(() => expect(exposure()).toBe(0.5));
  });
  it("keeps a typed value inside its limits", async () => {
    await open("picture");
    const field = screen.getByRole("textbox", { name: "Contrast" });
    await userEvent.clear(field);
    await userEvent.type(field, "99{Enter}");
    await waitFor(() => expect(get().config.looks["sample-a"].contrast).toBe(1.5));
  });
  it("says when a build cannot use them", async () => {
    set({ config: { ...get().config, active_build_id: "sample-b" } });
    await open("picture");
    expect(await screen.findByText("This build cannot use these")).toBeTruthy();
  });
});

describe("community", () => {
  it("shows a missing score as missing, never as zero", async () => {
    await open("community");
    const row = (await screen.findAllByText("Sample without a score"))[0].closest("tr") as HTMLElement;
    expect(row.textContent).toContain("–");
    expect(row.textContent).not.toMatch(/\b0(\.0)?\b/);
  });
});
