// Paths without a library. `/` home, `/pair` (`?code=…` from a pairing link, `?origin=…` to pair a Mac
// again), `/dispatch`, and a Job at `/jobs/<Mac origin, encoded>/<id>`, with `/file?path=…` and
// `/sketch?id=…`, `/document?page=…` and `/artifact?id=…` under it for what the Job showed, `/artifacts` for the list of them, `/try?id=…` for a Ready to try card, a draft Job at `/drafts/<Mac origin, encoded>/<id>`, a project's first mate at `/mate/<Mac origin>/<id>` with its settings at
// `/mate/<Mac origin>/<id>/settings`, a lead at `/leads/<Mac origin>/<id>`, and a project's ideas at
// `/ideas/<Mac origin>/<project id>` with an idea's page at `/ideas/<Mac origin>/<project id>/<row id>`. `_` for the Mac is a push that did not say which.

import { useSyncExternalStore } from "react";
import type { ReactNode } from "react";

const listeners = new Set<() => void>();
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  window.addEventListener("popstate", listener);
  return () => {
    listeners.delete(listener);
    window.removeEventListener("popstate", listener);
  };
};

export const usePath = () =>
  useSyncExternalStore(subscribe, () => window.location.pathname + window.location.search);

export function go(path: string, replace = false): void {
  if (replace) window.history.replaceState(null, "", path);
  else window.history.pushState(null, "", path);
  listeners.forEach((listener) => listener());
}

const LIST = "pocket.list";
const keptList = (): "/" | "/jobs" => {
  try {
    return localStorage.getItem(LIST) === "/jobs" ? "/jobs" : "/";
  } catch {
    return "/";
  }
};
/** The list he last stood on, To review or Jobs, which a Job's Home goes back to and the app opens on. */
let lastList = keptList();
/** The list kept when the page loaded, before the first screen stands on one. */
export const launchList = lastList;
export const onList = (list: "/" | "/jobs"): void => {
  if (list === lastList) return;
  lastList = list;
  try {
    localStorage.setItem(LIST, list);
  } catch {
    // Unkept, the app opens on To review next time.
  }
};
export const backToList = (): void => go(lastList);

/** Hidden this long, the app comes back on the list. */
const AWAY_MS = 5 * 60_000;

/**
 * iOS resumes a suspended Home Screen app on whatever it last showed. A while later that is an old Job, so it opens on the list he last stood on.
 * Dispatch and Pair stay, since he may be typing there. A tapped push loads a fresh page, which has no time hidden, and its Job opens.
 */
export function homeWhenBack(): void {
  let hidden: number | undefined;
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") {
      hidden ??= Date.now();
      return;
    }
    const away = hidden === undefined ? 0 : Date.now() - hidden;
    hidden = undefined;
    if (away < AWAY_MS) return;
    const { screen } = routeOf(window.location.pathname + window.location.search);
    if (
      screen === "job" ||
      screen === "draft" ||
      screen === "file" ||
      screen === "sketch" ||
      screen === "document" ||
      screen === "artifact" ||
      screen === "artifacts" ||
      screen === "judge" ||
      screen === "try" ||
      screen === "mate" ||
      screen === "mate_settings" ||
      screen === "lead" ||
      screen === "ideas" ||
      screen === "idea"
    )
      go(keptList(), true);
  });
}

export type Route =
  | {
      screen: "home";
    }
  | {
      screen: "jobs";
    }
  | {
      screen: "pair";
      code: string;
      origin?: string;
    }
  | {
      screen: "dispatch";
    }
  | {
      screen: "job";
      origin: string | undefined;
      id: string;
    }
  | {
      screen: "draft";
      origin: string;
      id: string;
    }
  | {
      screen: "file";
      origin: string;
      id: string;
      path: string;
      source: "shown" | "repository";
    }
  | {
      screen: "sketch";
      origin: string;
      id: string;
      sketch: string;
    }
  | {
      screen: "document";
      origin: string;
      id: string;
      page: string;
    }
  | {
      screen: "artifact";
      origin: string;
      id: string;
      artifact: string;
    }
  | {
      screen: "artifacts";
      origin: string;
      id: string;
    }
  | {
      screen: "judge";
      origin: string;
      id: string;
    }
  | {
      screen: "try";
      origin: string;
      id: string;
      card: string;
    }
  | {
      screen: "mate" | "mate_settings" | "lead";
      origin: string;
      id: string;
    }
  | {
      screen: "ideas";
      origin: string;
      project: string;
    }
  | {
      screen: "idea";
      origin: string;
      project: string;
      row: string;
    };

export const jobPath = (origin: string, id: string) =>
  `/jobs/${encodeURIComponent(origin)}/${encodeURIComponent(id)}`;
export const draftPath = (origin: string, id: string) =>
  `/drafts/${encodeURIComponent(origin)}/${encodeURIComponent(id)}`;
export const filePath = (origin: string, id: string, path: string, source = "shown") =>
  `${jobPath(origin, id)}/file?path=${encodeURIComponent(path)}${source === "repository" ? "&source=repository" : ""}`;
export const sketchPath = (origin: string, id: string, sketch: string) =>
  `${jobPath(origin, id)}/sketch?id=${encodeURIComponent(sketch)}`;
export const documentPath = (origin: string, id: string, page: string) =>
  `${jobPath(origin, id)}/document?page=${encodeURIComponent(page)}`;
export const artifactPath = (origin: string, id: string, artifact: string) =>
  `${jobPath(origin, id)}/artifact?id=${encodeURIComponent(artifact)}`;
export const judgePath = (origin: string, id: string) => `${jobPath(origin, id)}/judge`;
export const artifactsPath = (origin: string, id: string) => `${jobPath(origin, id)}/artifacts`;
export const tryPath = (origin: string, id: string, card: string) =>
  `${jobPath(origin, id)}/try?id=${encodeURIComponent(card)}`;
export const matePath = (origin: string, id: string) =>
  `/mate/${encodeURIComponent(origin)}/${encodeURIComponent(id)}`;
export const mateSettingsPath = (origin: string, id: string) => `${matePath(origin, id)}/settings`;
export const leadPath = (origin: string, id: string) =>
  `/leads/${encodeURIComponent(origin)}/${encodeURIComponent(id)}`;
export const ideasPath = (origin: string, project: string) =>
  `/ideas/${encodeURIComponent(origin)}/${encodeURIComponent(project)}`;
export const ideaPath = (origin: string, project: string, row: string) =>
  `${ideasPath(origin, project)}/${encodeURIComponent(row)}`;
export const pairPath = (origin?: string) =>
  origin === undefined ? "/pair" : `/pair?origin=${encodeURIComponent(origin)}`;

export function routeOf(whole: string): Route {
  const url = new URL(whole, "http://pocket");
  const query = url.searchParams;
  if (url.pathname === "/pair") {
    const origin = query.get("origin");
    return {
      screen: "pair",
      code: query.get("code") ?? "",
      ...(origin === null
        ? {}
        : {
            origin,
          }),
    };
  }
  if (url.pathname === "/jobs")
    return {
      screen: "jobs",
    };
  if (url.pathname === "/dispatch")
    return {
      screen: "dispatch",
    };
  const mate = /^\/(mate|leads)\/([^/]+)\/([^/]+)(\/settings)?$/.exec(url.pathname);
  if (mate !== null)
    return {
      screen: mate[1] === "leads" ? "lead" : mate[4] === undefined ? "mate" : "mate_settings",
      origin: decodeURIComponent(mate[2]!),
      id: decodeURIComponent(mate[3]!),
    };
  const ideas = /^\/ideas\/([^/]+)\/([^/]+)(?:\/([^/]+))?$/.exec(url.pathname);
  if (ideas !== null) {
    const origin = decodeURIComponent(ideas[1]!);
    const project = decodeURIComponent(ideas[2]!);
    return ideas[3] === undefined
      ? {
          screen: "ideas",
          origin,
          project,
        }
      : {
          screen: "idea",
          origin,
          project,
          row: decodeURIComponent(ideas[3]),
        };
  }
  const draft = /^\/drafts\/([^/]+)\/([^/]+)$/.exec(url.pathname);
  if (draft !== null)
    return {
      screen: "draft",
      origin: decodeURIComponent(draft[1]!),
      id: decodeURIComponent(draft[2]!),
    };
  const job =
    /^\/jobs\/([^/]+)\/([^/]+)(?:\/(file|sketch|document|artifact|artifacts|judge|try))?$/.exec(
      url.pathname,
    );
  if (job !== null) {
    const mac = decodeURIComponent(job[1]!);
    const id = decodeURIComponent(job[2]!);
    if (job[3] === "file" && mac !== "_")
      return {
        screen: "file",
        origin: mac,
        id,
        path: query.get("path") ?? "",
        source: query.get("source") === "repository" ? "repository" : "shown",
      };
    if (job[3] === "sketch" && mac !== "_")
      return {
        screen: "sketch",
        origin: mac,
        id,
        sketch: query.get("id") ?? "",
      };
    if (job[3] === "document" && mac !== "_")
      return {
        screen: "document",
        origin: mac,
        id,
        page: query.get("page") ?? "",
      };
    if (job[3] === "artifact" && mac !== "_")
      return {
        screen: "artifact",
        origin: mac,
        id,
        artifact: query.get("id") ?? "",
      };
    if (job[3] === "artifacts" && mac !== "_")
      return {
        screen: "artifacts",
        origin: mac,
        id,
      };
    if (job[3] === "judge" && mac !== "_")
      return {
        screen: "judge",
        origin: mac,
        id,
      };
    if (job[3] === "try" && mac !== "_")
      return {
        screen: "try",
        origin: mac,
        id,
        card: query.get("id") ?? "",
      };
    return {
      screen: "job",
      origin: mac === "_" ? undefined : mac,
      id,
    };
  }
  return {
    screen: "home",
  };
}

export function Link({
  to,
  className,
  children,
}: {
  to: string;
  className?: string;
  children: ReactNode;
}) {
  return (
    <a
      href={to}
      className={className}
      onClick={(event) => {
        event.preventDefault();
        go(to);
      }}
    >
      {children}
    </a>
  );
}
