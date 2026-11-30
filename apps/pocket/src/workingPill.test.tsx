// @vitest-environment happy-dom
// The Job thread's working line: what the agent is doing, how long the turn has run, and a Stop that says its word.

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

(
  globalThis as {
    IS_REACT_ACT_ENVIRONMENT?: boolean;
  }
).IS_REACT_ACT_ENVIRONMENT = true;

const NOW = new Date("2026-11-30T12:00:00Z");

let root: Root | undefined;
let host: HTMLElement;

// The window's clock reads `Date.now()` when it loads, so it loads after the fake time is set.
async function draw(props: { doing?: string; turnSince?: string; onStop?: () => void }) {
  const { WorkingPill } = await import("./kit/components/compositions/SessionThread/WorkingPill");
  host = document.createElement("div");
  document.body.replaceChildren(host);
  await act(async () => {
    root = createRoot(host);
    root.render(<WorkingPill {...props} />);
  });
}

const stop = () => host.querySelector<HTMLButtonElement>("button[data-stop]");

beforeEach(() => {
  vi.resetModules();
  vi.useFakeTimers({
    now: NOW,
  });
});

afterEach(async () => {
  await act(async () => root?.unmount());
  root = undefined;
  vi.useRealTimers();
});

describe("the working line", () => {
  it("says what the agent is doing", async () => {
    await draw({
      doing: "Reading the manifest",
    });
    expect(host.textContent).toContain("Reading the manifest");
    expect(host.textContent).not.toContain("Thinking");
  });

  it("says Thinking when nothing says what the agent is doing", async () => {
    await draw({});
    expect(host.textContent).toContain("Thinking");
  });

  it("says how long the turn has run", async () => {
    await draw({
      turnSince: new Date(NOW.getTime() - 42_000).toISOString(),
    });
    expect(host.textContent).toContain("42s");
  });

  it("offers a Stop button that says Stop, and pressing it ends the turn", async () => {
    const onStop = vi.fn();
    await draw({
      onStop,
    });
    const button = stop();
    expect(button?.tagName).toBe("BUTTON");
    expect(button?.textContent?.trim()).toBe("Stop");
    expect(button?.getAttribute("aria-label")).toBe("Stop");
    await act(async () => button?.click());
    expect(onStop).toHaveBeenCalledTimes(1);
  });

  it("offers no Stop where nothing can stop the turn", async () => {
    await draw({});
    expect(stop()).toBeNull();
  });
});
