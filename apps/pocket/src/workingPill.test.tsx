// @vitest-environment happy-dom
// The Job thread's working line: what the agent is doing, how long the turn has run, and a Stop that says its word.

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { RunningWork } from "./wire";

(
  globalThis as {
    IS_REACT_ACT_ENVIRONMENT?: boolean;
  }
).IS_REACT_ACT_ENVIRONMENT = true;

const NOW = new Date("2026-11-30T12:00:00Z");

let root: Root | undefined;
let host: HTMLElement;

// The window's clock reads `Date.now()` when it loads, so it loads after the fake time is set.
async function draw(props: {
  doing?: string;
  turnSince?: string;
  onStop?: () => void;
  background?: readonly RunningWork[];
  onStopRunning?: (id: string) => void;
}) {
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

const ago = (seconds: number) => new Date(NOW.getTime() - seconds * 1000).toISOString();
const COMMAND: RunningWork = {
  kind: "background_task",
  id: "t1",
  what: "pnpm dev",
  since: ago(65),
};
const SUBAGENT: RunningWork = {
  kind: "subagent",
  id: "a7",
  what: "Audit the wire",
  since: ago(12),
};
const section = () => host.querySelector<HTMLElement>("section[aria-label='In the background']");
const stopOf = (name: string) =>
  host.querySelector<HTMLButtonElement>(`button[aria-label='Stop ${name}']`);

describe("the In the background section", () => {
  it("lists a command and a subagent, each with its kind and how long it has run", async () => {
    await draw({
      background: [
        COMMAND,
        SUBAGENT,
      ],
    });
    const rows = Array.from(section()?.querySelectorAll("li") ?? []).map((row) => row.textContent);
    expect(section()?.textContent).toContain("In the background");
    expect(rows).toHaveLength(2);
    expect(rows[0]).toContain("command");
    expect(rows[0]).toContain("pnpm dev");
    expect(rows[0]).toContain("1m 05s");
    expect(rows[1]).toContain("subagent");
    expect(rows[1]).toContain("Audit the wire");
    expect(rows[1]).toContain("12s");
  });

  it("is absent where nothing runs in the background", async () => {
    await draw({});
    expect(section()).toBeNull();
  });

  it("stops one row by its id, and leaves the turn running", async () => {
    const onStop = vi.fn();
    const onStopRunning = vi.fn();
    await draw({
      onStop,
      onStopRunning,
      background: [
        COMMAND,
        SUBAGENT,
      ],
    });
    await act(async () => stopOf("Audit the wire")?.click());
    expect(onStopRunning).toHaveBeenCalledExactlyOnceWith("a7");
    expect(onStop).not.toHaveBeenCalled();
  });

  it("leaves the turn's own Stop ending the turn", async () => {
    const onStop = vi.fn();
    const onStopRunning = vi.fn();
    await draw({
      onStop,
      onStopRunning,
      background: [
        COMMAND,
      ],
    });
    await act(async () => stop()?.click());
    expect(onStop).toHaveBeenCalledTimes(1);
    expect(onStopRunning).not.toHaveBeenCalled();
  });
});

// The thread's whole module loads in the first draw, which a busy run of the suite takes past the default five seconds.
const LOADS = 30_000;

describe("the thread's foot", () => {
  async function drawThread(background: readonly RunningWork[], working: boolean) {
    const { SessionThread } = await import(
      "./kit/components/compositions/SessionThread/SessionThread"
    );
    host = document.createElement("div");
    document.body.replaceChildren(host);
    await act(async () => {
      root = createRoot(host);
      root.render(
        <SessionThread
          rows={[
            {
              id: "r1",
              at: ago(90),
              kind: "tool",
              text: "Agent Audit the wire",
              subagent: {
                id: "a7",
                task: "Audit the wire",
                state: "running",
                since: ago(12),
              },
            },
          ]}
          working={working}
          background={background}
          onStopRunning={() => undefined}
          onAnswer={() => undefined}
          onOpenSession={() => undefined}
        />,
      );
    });
  }

  it(
    "draws no separate subagents card, and the one section lists a subagent once",
    async () => {
      await drawThread(
        [
          SUBAGENT,
          COMMAND,
        ],
        true,
      );
      expect(host.querySelector(".armada-subagents")).toBeNull();
      expect(host.querySelectorAll("section[aria-label='In the background']")).toHaveLength(1);
      expect(host.querySelectorAll("section[aria-label='In the background'] li")).toHaveLength(2);
    },
    LOADS,
  );

  it(
    "draws the section alone where no turn works and the agent left work running",
    async () => {
      await drawThread(
        [
          COMMAND,
        ],
        false,
      );
      expect(host.querySelector(".armada-subagents")).toBeNull();
      expect(host.querySelector("button[data-stop]")).toBeNull();
      expect(stopOf("pnpm dev")).not.toBeNull();
    },
    LOADS,
  );
});
