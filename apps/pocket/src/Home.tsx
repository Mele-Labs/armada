// Home: every paired Mac's live Jobs in one list, drawn as native's Jobs list: under the notch bar, a search, a project
// and a scope, then Needs you and Ready for you over every project, then a heading per project and its Jobs, each Job
// another started folded under its starter. A Job in no project is listed only under All, headed by its repository.
// A Mac that forgot the phone, or is not answering, is a row of its own at the top.

import { useRef, useState } from "react";
import { ChevronDown, ChevronRight, Lightbulb, Search } from "lucide-react";
import { bucketOf } from "./kit/components/compositions/SessionFrame/SessionFrame";

import type { FirstMateContract } from "./wire";

import { accentOf, mateName, mateRoute, useRead } from "./firstMate";
import { actsOn } from "./jobState";
import { homeOf, useFleet, type Item, type Line } from "./fleet";
import { projectOf } from "./ideaRows";
import { JobRow, MacRow, MateRow } from "./JobList";
import { readyOf } from "./rowState";
import { Notch } from "./Notch";
import { Places } from "./ToReview";
import {
  draftPath,
  go,
  ideasPath,
  jobPath,
  leadPath,
  matePath,
  mateSettingsPath,
  pairPath,
} from "./router";
import { Loading } from "./ui";

/** Which Jobs the list holds, as native's scope does; the phone has no ended Jobs to show. */
const SCOPES = {
  needs: "Needs you",
  active: "Active",
  paused: "Paused",
  drafts: "Drafts",
  all: "All",
} as const;
type Scope = keyof typeof SCOPES;

/** The picked project's first mate, pinned over the list, read with its contract for its name, its colour and whether it runs. */
function PinnedMate({ item }: { item: Item }) {
  const { session } = item;
  const [contract] = useRead<FirstMateContract>(
    item.mac.machine,
    session.project_id === undefined ? undefined : mateRoute(session.project_id),
  );
  const held = contract.value;
  const look =
    held?.on === false || session.ended_at !== undefined
      ? "off"
      : held?.past_cap_since !== undefined
        ? "capped"
        : "on";
  const origin = item.mac.machine.origin;
  return (
    <div className="pk-mate-pin">
      <MateRow
        name={mateName(held, session.title)}
        accent={accentOf(held)}
        look={look}
        waiting={session.waiting}
        onOpen={() => go((look === "off" ? mateSettingsPath : matePath)(origin, session.id))}
      />
    </div>
  );
}

const inScope = (scope: Scope, item: Item): boolean => {
  const draft = item.session.held || item.session.blank === true;
  switch (scope) {
    case "needs":
      return bucketOf(item.state) === "needs" && item.state !== "paused" && !readyOf(item);
    case "active":
      return item.state !== "paused";
    case "paused":
      return item.state === "paused";
    case "drafts":
      return draft;
    case "all":
      return true;
  }
};

const FOLDS = "pocket.folded";
const keyOf = (item: Item) => `${item.mac.machine.origin} ${item.session.id}`;
const PICKED = "pocket.project";
/** A project's row value and a lone repository's, so a repository named like a project is its own row. */
const projectRow = (name: string) => `project ${name}`;
const repositoryRow = (name: string) => `repository ${name}`;
const keptFolds = (): Set<string> => {
  try {
    return new Set(JSON.parse(localStorage.getItem(FOLDS) ?? "[]") as string[]);
  } catch {
    return new Set();
  }
};

/**
 * The lines a group draws: a folded starter's sub-Jobs leave the list and ride on it as glyphs. Active leaves out a
 * paused Job, as native's does, unless a sub-Job of it is not paused, which keeps its starter in view.
 */
function shownOf(lines: readonly Line[], folded: ReadonlySet<string>) {
  const shown: {
    line: Line;
    kids: Item[];
  }[] = [];
  let under = Number.POSITIVE_INFINITY;
  lines.forEach((line, at) => {
    if (line.depth > under) return;
    under = Number.POSITIVE_INFINITY;
    const kids: Item[] = [];
    for (const next of lines.slice(at + 1)) {
      if (next.depth <= line.depth) break;
      kids.push(next.item);
    }
    if (
      [
        line.item,
        ...kids,
      ].every((one) => one.state === "paused")
    ) {
      under = line.depth;
      return;
    }
    if (kids.length > 0 && folded.has(keyOf(line.item))) under = line.depth;
    shown.push({
      line,
      kids,
    });
  });
  return shown;
}

export function Home() {
  const fleet = useFleet();
  const { several, mates, needs, ready, repositories, projects, lone, troubled } = homeOf(fleet);
  const [scope, setScope] = useState<Scope>("active");
  const [words, setWords] = useState("");
  const [kept, setKept] = useState(() => localStorage.getItem(PICKED) ?? "");
  const [folded, setFolded] = useState(keptFolds);
  const search = useRef<HTMLInputElement>(null);
  const fold = (item: Item) => {
    const next = new Set(folded);
    if (!next.delete(keyOf(item))) next.add(keyOf(item));
    localStorage.setItem(
      FOLDS,
      JSON.stringify([
        ...next,
      ]),
    );
    setFolded(next);
  };
  /** A search or a narrower scope lists the Jobs it finds on their own, out of their starters' folds. */
  const narrowed = scope !== "active" || words.trim() !== "";
  const match = (item: Item) =>
    inScope(scope, item) &&
    (item.session.title ?? "").toLowerCase().includes(words.trim().toLowerCase());
  const rows = [
    ...projects.map((name) => ({
      value: projectRow(name),
      name,
      lone: false,
    })),
    ...lone.map((name) => ({
      value: repositoryRow(name),
      name,
      lone: true,
    })),
  ];
  /** The last row picked; one no longer listed gives way to the first project, else the first repository. */
  const picked = rows.some((one) => one.value === kept) ? kept : rows[0]?.value;
  const pick = (value: string) => {
    localStorage.setItem(PICKED, value);
    setKept(value);
  };
  const inPick = (item: Item) =>
    picked ===
    (item.session.project === undefined
      ? repositoryRow(item.session.repository ?? "")
      : projectRow(item.session.project));
  const pickedRow = rows.find((one) => one.value === picked);
  const ideasOf =
    pickedRow === undefined || pickedRow.lone ? undefined : projectOf(fleet.macs, pickedRow.name);
  const mate = mates.find((one) => one.session.project !== undefined && inPick(one));
  const groups = repositories
    .filter((one) => (one.project ? projectRow(one.name) : repositoryRow(one.name)) === picked)
    .map((one) => ({
      name: one.name,
      shown: narrowed
        ? one.lines
            .filter((line) => match(line.item))
            .map((line) => ({
              line: {
                ...line,
                depth: 0,
                through: [],
                last: true,
              },
              kids: [],
            }))
        : shownOf(one.lines, folded),
    }))
    .filter((one) => one.shown.length > 0);
  /** Needs you, then Ready for you: each Job on its own line, under the project filter and the scope. */
  const lifted = [
    {
      look: "needs",
      name: "Needs you",
      items: needs,
    },
    {
      look: "ready",
      name: "Ready for you",
      items: ready,
    },
  ]
    .map((group) => ({
      ...group,
      shown: group.items
        .filter(inPick)
        .filter(match)
        .map((item) => ({
          line: {
            item,
            depth: 0,
            through: [],
            last: true,
          },
          kids: [],
        })),
    }))
    .filter((group) => group.shown.length > 0);
  return (
    <section className="pk-screen" aria-label="Home">
      <Notch
        macs={fleet.macs}
        at={fleet.at}
        place="jobs"
        onSearch={() => search.current?.focus()}
        projects={{
          rows,
          shown: picked,
          onShow: pick,
          onDrafts: () => setScope("drafts"),
        }}
      />
      <Places here="jobs" />
      <div className="pk-tools">
        <label className="pk-search">
          <Search size={14} aria-hidden="true" />
          <input
            ref={search}
            type="search"
            placeholder="Search Jobs"
            aria-label="Search Jobs"
            value={words}
            onChange={(event) => setWords(event.target.value)}
          />
        </label>
        <label className="pk-scope pk-scope--project">
          <select
            aria-label="Which project the list shows"
            value={picked ?? ""}
            onChange={(event) => pick(event.target.value)}
          >
            {rows
              .filter((one) => !one.lone)
              .map((one) => (
                <option key={one.value} value={one.value}>
                  {one.name}
                </option>
              ))}
            {lone.length === 0 ? null : (
              <optgroup label="Not in a project">
                {rows
                  .filter((one) => one.lone)
                  .map((one) => (
                    <option key={one.value} value={one.value}>
                      {one.name}
                    </option>
                  ))}
              </optgroup>
            )}
          </select>
          <ChevronDown size={14} aria-hidden="true" />
        </label>
        <label className="pk-scope">
          <select
            aria-label="Which Jobs the list holds"
            value={scope}
            onChange={(event) => setScope(event.target.value as Scope)}
          >
            {Object.entries(SCOPES).map(([value, name]) => (
              <option key={value} value={value}>
                {name}
              </option>
            ))}
          </select>
          <ChevronDown size={14} aria-hidden="true" />
        </label>
      </div>
      <div className="pk-body pk-home">
        {mate === undefined ? null : <PinnedMate key={keyOf(mate)} item={mate} />}
        {ideasOf === undefined ? null : (
          <div className="pk-mate-pin">
            <button
              type="button"
              className="pk-ideas-row"
              onClick={() => go(ideasPath(ideasOf.origin, ideasOf.project))}
            >
              <Lightbulb size={14} aria-hidden="true" />
              <span className="pk-ideas-row__name">Ideas</span>
              <ChevronRight size={14} aria-hidden="true" />
            </button>
          </div>
        )}
        {troubled.length === 0 ? null : (
          <ul className="pk-jobs" aria-label="Macs">
            {troubled.map((mac) => (
              <MacRow
                key={mac.machine.origin}
                mac={mac}
                onPair={() => go(pairPath(mac.machine.origin))}
              />
            ))}
          </ul>
        )}
        {lifted.length === 0 &&
        groups.length === 0 &&
        (!fleet.loaded || fleet.macs.some((mac) => mac.paired && mac.listed === undefined)) ? (
          <Loading />
        ) : null}
        {[
          ...lifted,
          ...groups.map((group) => ({
            ...group,
            look: undefined,
          })),
        ].map((group) => (
          <section key={group.name} className="pk-group" aria-label={group.name}>
            <h2 className="pk-group__head" data-look={group.look}>
              {group.name}
            </h2>
            <ul className="pk-jobs">
              {group.shown.map(({ line, kids }) => {
                const { session } = line.item;
                const origin = line.item.mac.machine.origin;
                return (
                  <JobRow
                    key={keyOf(line.item)}
                    line={line}
                    macs={fleet.macs}
                    several={several}
                    kids={kids}
                    folded={folded.has(keyOf(line.item))}
                    onFold={() => fold(line.item)}
                    onOpen={() =>
                      go(
                        (session.held
                          ? draftPath
                          : session.lead !== undefined
                            ? leadPath
                            : jobPath)(origin, session.id),
                      )
                    }
                    {...(line.item.state === "done"
                      ? {
                          onEnd: () =>
                            void actsOn(line.item.mac.machine, () => undefined)
                              .close({
                                session_id: session.id,
                              })
                              .catch(() => undefined),
                        }
                      : {})}
                  />
                );
              })}
            </ul>
          </section>
        ))}
      </div>
    </section>
  );
}
