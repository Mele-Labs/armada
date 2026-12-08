// Refresh preview from the phone: Fleet's `change_fleet_build` onto the preview, adopting the Jobs that are working. Where
// another Mac is linked, that Mac merges both Macs' ready offers and asks the other to build the same commit.

import { useSyncExternalStore } from "react";

import { call } from "./client";
import type { Machine } from "./machines";

/**
 * How long a Refresh Fleet took is shown as under way, at most. Fleet answers at once and the build takes minutes, so
 * without this the key looked untouched while the Mac built. The phone reads no restart state, so it cannot see one end
 * that never brings the branch in.
 */
const SHOWN_FOR_MS = 15 * 60_000;

let since: Record<string, number> = {};
const watchers = new Set<() => void>();
const watching = (watch: () => void) => {
  watchers.add(watch);
  return () => watchers.delete(watch);
};
const set = (origin: string, at: number | undefined) => {
  const { [origin]: _, ...rest } = since;
  since =
    at === undefined
      ? rest
      : {
          ...rest,
          [origin]: at,
        };
  watchers.forEach((watch) => watch());
};

/** The Mac's Refresh is over: its build holds what was ready, or Fleet refused it. */
export const refreshEnded = (origin: string) => {
  if (since[origin] !== undefined) set(origin, undefined);
};

/** Whether a Refresh of this Mac is being sent or building, from the press until its build holds what was ready. */
export function useRefreshing(origin: string): boolean {
  const at = useSyncExternalStore(watching, () => since[origin]);
  return at !== undefined && Date.now() - at < SHOWN_FOR_MS;
}

export const refreshPreview = async (machine: Machine, app?: "pocket"): Promise<void> => {
  set(machine.origin, Date.now());
  try {
    await call(machine, "/api/fleet/build/change", {
      method: "POST",
      body: {
        build: "preview",
        ...(app === undefined
          ? {}
          : {
              app,
            }),
        adopt: true,
      },
    });
  } catch (why) {
    refreshEnded(machine.origin);
    throw why;
  }
};
