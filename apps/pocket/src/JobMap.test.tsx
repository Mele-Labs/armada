// @vitest-environment happy-dom
// The Now band of a Job's map card: the number of Jobs below it that run at once, with the two squares that set it.

import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { phoneMap } from "./fixture/jobMap";
import type { Machine } from "./machines";
import type { JobMap } from "./wire";

(
  globalThis as {
    IS_REACT_ACT_ENVIRONMENT?: boolean;
  }
).IS_REACT_ACT_ENVIRONMENT = true;

const NOW = Date.parse("2026-11-30T12:00:00Z");

const client = vi.hoisted(() => ({
  maps: {} as Record<string, unknown>,
  posts: [] as {
    path: string;
    body: unknown;
  }[],
  refuse: undefined as string | undefined,
}));

vi.mock("./client", async (original) => ({
  ...(await original<typeof import("./client")>()),
  getJson: async (_machine: Machine, path: string) =>
    client.maps[new URL(path, "https://mac").searchParams.get("session_id") ?? ""],
  call: async (
    _machine: Machine,
    path: string,
    init: {
      body?: unknown;
    } = {},
  ) => {
    client.posts.push({
      path,
      body: init.body,
    });
    if (client.refuse !== undefined) {
      const { Refused } = await import("./client");
      throw new Refused(409, client.refuse);
    }
    return new Response("{}");
  },
}));

const machine = {
  origin: "https://mac",
  name: "Studio",
  deviceId: "phone",
  key: undefined as unknown as CryptoKey,
} satisfies Machine;

let root: Root | undefined;
let host: HTMLElement;

async function draw(map: JobMap, as: "own" | "family") {
  client.maps = {
    [map.session_id]: map,
  };
  localStorage.setItem(`pocket:${machine.origin}:${as === "own" ? "p1" : "c1:from"}:map`, "open");
  const { JobMapLine, JobStarterLine } = await import("./JobMap");
  host = document.createElement("div");
  document.body.replaceChildren(host);
  await act(async () => {
    root = createRoot(host);
    root.render(
      as === "own" ? (
        <JobMapLine machine={machine} id="p1" title="Pocket" openJob={() => undefined} />
      ) : (
        <JobStarterLine
          machine={machine}
          id="c1"
          from={{
            id: "p1",
            title: "Pocket",
          }}
          openJob={() => undefined}
        />
      ),
    );
  });
}

const button = (name: string) =>
  host.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`);
const number = () => host.querySelector('[role="status"]')?.textContent;
const press = (name: string) =>
  act(async () => {
    button(name)?.click();
  });
const sent = () =>
  client.posts.map(
    (one) =>
      (
        one.body as {
          places: number;
        }
      ).places,
  );

beforeEach(() => {
  vi.resetModules();
  vi.useFakeTimers({
    now: NOW,
    toFake: [
      "Date",
    ],
  });
  client.posts = [];
  client.refuse = undefined;
  localStorage.clear();
});

afterEach(async () => {
  await act(async () => root?.unmount());
  root = undefined;
  vi.useRealTimers();
});

describe("the places stepper in the Now band", () => {
  it("sends the number one up or one down and shows it at once", async () => {
    await draw(
      {
        ...phoneMap(NOW),
        places: 4,
      },
      "own",
    );
    expect(number()).toBe("4 at a time");
    await press("More at once");
    expect(client.posts[0]).toEqual({
      path: "/api/sessions/change_places",
      body: {
        session_id: "p1",
        places: 5,
      },
    });
    expect(number()).toBe("5 at a time");
    await press("Fewer at once");
    await press("Fewer at once");
    expect(sent()).toEqual([
      5,
      4,
      3,
    ]);
    expect(number()).toBe("3 at a time");
  });

  it("is a real button for each press, and the band keeps its name", async () => {
    await draw(
      {
        ...phoneMap(NOW),
        places: 4,
      },
      "own",
    );
    expect(button("Fewer at once")?.type).toBe("button");
    expect(
      host.querySelector('section[aria-label="Now · 4 at a time"] .pk-map__band-head')?.textContent,
    ).toBe("Now ·4 at a time");
  });

  it("stops at 1 and at 8 and sends nothing past them", async () => {
    await draw(
      {
        ...phoneMap(NOW),
        places: 1,
      },
      "own",
    );
    expect(button("Fewer at once")?.getAttribute("aria-disabled")).toBe("true");
    expect(button("More at once")?.getAttribute("aria-disabled")).toBe("false");
    await press("Fewer at once");
    expect(client.posts).toEqual([]);

    await draw(
      {
        ...phoneMap(NOW),
        places: 8,
      },
      "own",
    );
    expect(button("More at once")?.getAttribute("aria-disabled")).toBe("true");
    expect(button("Fewer at once")?.getAttribute("aria-disabled")).toBe("false");
    await press("More at once");
    expect(client.posts).toEqual([]);
  });

  it("puts the number back and says why when Fleet refuses", async () => {
    client.refuse = "Jobs run from 1 to 8 at a time.";
    await draw(
      {
        ...phoneMap(NOW),
        places: 4,
      },
      "own",
    );
    await press("More at once");
    expect(number()).toBe("4 at a time");
    expect(host.textContent).toContain("Jobs run from 1 to 8 at a time.");
  });

  it("draws no stepper on the card of the Job that started this one", async () => {
    await draw(
      {
        ...phoneMap(NOW),
        places: 4,
      },
      "family",
    );
    expect(
      host.querySelector('section[aria-label="Now · 4 at a time"] .pk-map__band-head')?.textContent,
    ).toBe("Now ·4 at a time");
    expect(button("Fewer at once")).toBeNull();
    expect(button("More at once")).toBeNull();
    expect(host.querySelector('[role="status"]')).toBeNull();
  });
});
