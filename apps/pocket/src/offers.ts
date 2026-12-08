// The branches offered for each Mac's preview, read from `/api/fleet/build/offers`: what Fleet's check found and whether
// the running build holds each. The phone hears no event for an offer, so the list is read again on every change the
// Mac's stream tells of, and every few seconds while a screen reads it.

import { useEffect, useSyncExternalStore } from "react";

import { getJson } from "./client";
import { onChange } from "./fleet";
import type { Machine } from "./machines";
import type { PreviewOffers } from "./wire";

/** How often the list is read while a screen shows it, since no event says an offer's check moved. */
const EVERY_MS = 10_000;

let reads: Record<string, PreviewOffers> = {};
const watchers = new Set<() => void>();
const watching = (watch: () => void) => {
  watchers.add(watch);
  return () => watchers.delete(watch);
};

/** Reads one Mac's offers again. A Mac that does not answer keeps what it last said. */
export async function readOffers(machine: Machine): Promise<void> {
  try {
    const offers = await getJson<PreviewOffers>(machine, "/api/fleet/build/offers");
    reads = {
      ...reads,
      [machine.origin]: offers,
    };
    watchers.forEach((watch) => watch());
  } catch {
    // An older Fleet without the route, or one not answering: the rows fall back to each card's own `in_build`.
  }
}

/** Each Mac's offers as last read, keyed by origin, read while mounted. */
export function useOffers(machines: readonly Machine[]): Record<string, PreviewOffers> {
  const seen = useSyncExternalStore(watching, () => reads);
  const origins = machines.map((one) => one.origin).join(" ");
  useEffect(() => {
    const all = () => machines.forEach((machine) => void readOffers(machine));
    all();
    const every = setInterval(all, EVERY_MS);
    const stop = onChange((origin) => {
      const machine = machines.find((one) => one.origin === origin);
      if (machine !== undefined) void readOffers(machine);
    });
    return () => {
      clearInterval(every);
      stop();
    };
  }, [
    origins,
  ]);
  return seen;
}

/** Where one Job's offer stands against the running preview, as native's Jobs list says it. */
export type Built = "in" | "not_in" | "building" | "checking" | "off";

/** The offer of `branch`, its state against the build, and Fleet's reason where its check failed it. */
export function builtOf(
  offers: PreviewOffers | undefined,
  branch: string,
  inBuild: boolean,
):
  | {
      built: Built;
      why?: string;
    }
  | undefined {
  const pocket = offers?.app_branches?.pocket;
  if (inBuild && pocket === undefined)
    return {
      built: "in",
    };
  const offer = offers?.offers.find((one) => one.branch === branch && one.mac === undefined);
  if (offer === undefined) return undefined;
  if (pocket !== undefined && !pocket.includes(branch)) return undefined;
  const held =
    pocket === undefined ? offer.in_build : offers?.app_installed?.pocket?.[branch] === offer.tip;
  if (held)
    return {
      built: "in",
    };
  if (offer.state === "checking")
    return {
      built: "checking",
    };
  if (offer.state === "failed")
    return {
      built: "off",
      ...(offer.why === undefined
        ? {}
        : {
            why: offer.why,
          }),
    };
  // No build is known to hold it while the Mac restarts, which is most likely bringing it in.
  if (offers?.restarting === true)
    return {
      built: "building",
    };
  return {
    built: "not_in",
  };
}

/** The row's sentence, native's words for each state. */
export function builtSaid(built: Built, why?: string): string {
  switch (built) {
    case "in":
      return "In your preview: waits on your Looks good";
    case "not_in":
      return "Not in your preview yet: Refresh preview brings it in";
    case "building":
      return "Your Mac is building the preview";
    case "checking":
      return "Checking that the build will work";
    case "off":
      return why === undefined
        ? "Off the preview list: Fleet's check failed it"
        : `Off the preview list: ${why}`;
  }
}
