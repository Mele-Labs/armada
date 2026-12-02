// To review, the screen Pocket opens on: everything every Job waits on, over every paired Mac, each answered in place.
// Groups stand as Fleet orders them: each sub project under its goal, then each feature, then the Jobs in neither. The
// switch under the bar goes between this and the Jobs list.

import { Box, Eye } from "lucide-react";

import { FleetAskRow } from "./FleetAskRow";
import { useFleet } from "./fleet";
import { MacRow } from "./JobList";
import { Notch } from "./Notch";
import { ReadyToTryAll, ReviewItem } from "./ReviewItem";
import { go, pairPath } from "./router";
import { useToReview, type Group } from "./reviewList";
import { Loading, Trouble } from "./ui";

/** To review and Jobs, the two places the switch goes between. */
export function Places({ here }: { here: "review" | "jobs" }) {
  const place = (to: "review" | "jobs", path: string, label: string, Glyph: typeof Eye) => (
    <button
      type="button"
      className="pk-places__place"
      aria-current={here === to ? "page" : undefined}
      data-here={here === to || undefined}
      onClick={() => here !== to && go(path)}
    >
      <Glyph size={14} aria-hidden="true" />
      {label}
    </button>
  );
  return (
    <nav className="pk-places" aria-label="To review or Jobs">
      {place("review", "/", "To review", Eye)}
      {place("jobs", "/jobs", "Jobs", Box)}
    </nav>
  );
}

function Head({ group }: { group: Group }) {
  const { head } = group;
  if (head.kind === "sub_project")
    return (
      <h2 className="pk-rv-group__head" data-kind="sub_project" title={head.name}>
        {head.goal}
      </h2>
    );
  if (head.kind === "feature")
    return (
      <h2 className="pk-rv-group__head" data-kind="feature">
        <span>{head.title}</span>
        <span className="pk-rv-group__area">{head.area_title}</span>
      </h2>
    );
  return (
    <h2 className="pk-rv-group__head" data-kind="neither">
      No feature
    </h2>
  );
}

export function ToReview() {
  const fleet = useFleet();
  const { groups: read, fleet: asked, several, loaded, troubled } = useToReview();
  // One preview build holds every offered branch, so every Job ready to try is one card, ahead of the groups.
  const trying = read.flatMap((group) =>
    group.entries.filter(({ item }) => item.kind === "ready_to_try"),
  );
  // A Job that says it is done asks nothing but an end, so Done stands last, after everything that asks him.
  const done = read.flatMap((group) => group.entries.filter(({ item }) => item.kind === "done"));
  const groups = read
    .map((group) => ({
      ...group,
      entries: group.entries.filter(
        ({ item }) => item.kind !== "ready_to_try" && item.kind !== "done",
      ),
    }))
    .filter((group) => group.entries.length > 0);
  const down = fleet.macs.filter((mac) => !mac.paired);
  return (
    <section className="pk-screen" aria-label="To review">
      <Notch macs={fleet.macs} at={fleet.at} place="review" />
      <Places here="review" />
      <div className="pk-body pk-review">
        {down.length === 0 ? null : (
          <ul className="pk-jobs" aria-label="Macs">
            {down.map((mac) => (
              <MacRow
                key={mac.machine.origin}
                mac={mac}
                onPair={() => go(pairPath(mac.machine.origin))}
              />
            ))}
          </ul>
        )}
        {troubled.map(({ mac, says }) => (
          <Trouble
            key={mac.machine.origin}
            says={several ? `${mac.machine.name}: ${says}` : says}
          />
        ))}
        {trying.length === 0 ? null : <ReadyToTryAll entries={trying} several={several} />}
        {asked.length === 0 ? null : (
          <ul className="pk-rv-list" aria-label="Fleet">
            {asked.map((entry) => (
              <FleetAskRow
                key={`${entry.mac.machine.origin} ${entry.ask.row.id}`}
                entry={entry}
                several={several}
              />
            ))}
          </ul>
        )}
        {!loaded && read.length === 0 && asked.length === 0 ? (
          <Loading />
        ) : read.length === 0 && asked.length === 0 ? (
          <p className="pk-fact">Nothing waits on you.</p>
        ) : (
          groups.map((group) => (
            <section
              key={group.key}
              className="pk-rv-group"
              aria-label={
                group.head.kind === "sub_project"
                  ? group.head.goal
                  : group.head.kind === "feature"
                    ? group.head.title
                    : "No feature"
              }
            >
              <Head group={group} />
              <ul className="pk-rv-list">
                {group.entries.map(({ mac, item }) => (
                  <ReviewItem
                    key={`${mac.machine.origin} ${item.job.id} ${item.row.id}`}
                    mac={mac}
                    item={item}
                    several={several}
                  />
                ))}
              </ul>
            </section>
          ))
        )}
        {done.length === 0 ? null : (
          <section className="pk-rv-group" aria-label="Done">
            <h2 className="pk-rv-group__head" data-kind="done">
              Done
            </h2>
            <ul className="pk-rv-list">
              {done.map(({ mac, item }) => (
                <ReviewItem
                  key={`${mac.machine.origin} ${item.job.id} ${item.row.id}`}
                  mac={mac}
                  item={item}
                  several={several}
                />
              ))}
            </ul>
          </section>
        )}
      </div>
    </section>
  );
}
