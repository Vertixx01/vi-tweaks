/** Tests run the real interface against the sample answers, and can replace single answers with `reply`. */
import { cleanup, configure } from "@testing-library/react";
import { afterEach, vi } from "vitest";
import { call } from "@/lib/api";

vi.mock("@/lib/api", async (original) => {
  const real = await original<typeof import("@/lib/api")>();
  // The sample sends readings every second, which would undo what a test has just set up.
  return { ...real, call: vi.fn(real.call), on: async () => () => {} };
});

configure({ asyncUtilTimeout: 4000 });

type Answer = (args: Record<string, unknown>) => unknown;
const replaced = new Map<string, Answer>();
/** Answers one command with this instead of the sample. Throw to make it fail. */
export const reply = (command: string, answer: Answer) => void replaced.set(command, answer);
const sample = vi.mocked(call).getMockImplementation()!;
vi.mocked(call).mockImplementation((async (command: string, args = {}) => {
  const own = replaced.get(command);
  return own ? own(args) : sample(command, args);
}) as typeof call);

afterEach(() => {
  cleanup();
  replaced.clear();
  vi.mocked(call).mockClear();
});

// Browser parts jsdom leaves out.
globalThis.ResizeObserver = class {
  constructor(private seen: ResizeObserverCallback) {}
  observe(el: Element) { this.seen([{ target: el, contentRect: { width: 800, height: 450 } } as unknown as ResizeObserverEntry], this as unknown as ResizeObserver); }
  unobserve() {}
  disconnect() {}
};
Element.prototype.scrollIntoView = () => {};
Element.prototype.hasPointerCapture = () => false;
Element.prototype.setPointerCapture = () => {};
Element.prototype.releasePointerCapture = () => {};
HTMLCanvasElement.prototype.getContext = (() => null) as never;
