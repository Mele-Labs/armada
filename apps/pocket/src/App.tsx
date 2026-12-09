// The phone app: one route at a time, over every paired Mac. A phone with no Mac paired goes to Pair.

import { useEffect, useState } from "react";

import { ArtifactView } from "./Artifact";
import { ArtifactsView } from "./ArtifactsList";
import { JudgeView } from "./Judge";
import { Dispatch } from "./Dispatch";
import { DocumentView } from "./Document";
import { Draft } from "./Draft";
import { start, useFleet } from "./fleet";
import { Home } from "./Home";
import { IdeasView, IdeaView } from "./Ideas";
import { ToReview } from "./ToReview";
import { Job } from "./Job";
import { LeadView } from "./Lead";
import { MateView } from "./Mate";
import { MateSettings } from "./MateSettings";
import { Pair } from "./Pair";
import { subscribe } from "./push";
import { go, launchList, onList, routeOf, usePath, type Route } from "./router";
import { TryView } from "./ReadyToTry";
import { FileView, SketchView } from "./Shown";

let subscribed = false;

/**
 * Pair at launch is an address iOS kept, such as the pairing link the Home Screen app was added from, not a press.
 * It stands only for a Mac this phone does not hold: the one `?origin=` names, or the one serving a link's code.
 */
const keptPair = (
  route: Route & {
    screen: "pair";
  },
  held: readonly string[],
) => {
  const named = route.origin ?? (route.code === "" ? undefined : window.location.origin);
  return held.length > 0 && (named === undefined || held.includes(named));
};

function Screen({ route }: { route: Route }) {
  switch (route.screen) {
    case "home":
      onList("/");
      return <ToReview />;
    case "jobs":
      onList("/jobs");
      return <Home />;
    case "pair":
      return (
        <Pair
          code={route.code}
          {...(route.origin === undefined
            ? {}
            : {
                origin: route.origin,
              })}
        />
      );
    case "dispatch":
      return <Dispatch />;
    case "job":
      return <Job key={`${route.origin ?? "_"} ${route.id}`} origin={route.origin} id={route.id} />;
    case "draft":
      return <Draft key={`${route.origin} ${route.id}`} origin={route.origin} id={route.id} />;
    case "file":
      return (
        <FileView origin={route.origin} id={route.id} path={route.path} source={route.source} />
      );
    case "sketch":
      return <SketchView origin={route.origin} id={route.id} sketch={route.sketch} />;
    case "document":
      return <DocumentView origin={route.origin} id={route.id} page={route.page} />;
    case "artifact":
      return <ArtifactView origin={route.origin} id={route.id} artifact={route.artifact} />;
    case "judge":
      return <JudgeView origin={route.origin} id={route.id} />;
    case "artifacts":
      return <ArtifactsView origin={route.origin} id={route.id} />;
    case "try":
      return <TryView origin={route.origin} id={route.id} card={route.card} />;
    case "mate":
      return <MateView key={`${route.origin} ${route.id}`} origin={route.origin} id={route.id} />;
    case "mate_settings":
      return (
        <MateSettings key={`${route.origin} ${route.id}`} origin={route.origin} id={route.id} />
      );
    case "lead":
      return <LeadView key={`${route.origin} ${route.id}`} origin={route.origin} id={route.id} />;
    case "ideas":
      return (
        <IdeasView
          key={`${route.origin} ${route.project}`}
          origin={route.origin}
          project={route.project}
        />
      );
    case "idea":
      return (
        <IdeaView
          key={`${route.origin} ${route.project} ${route.row}`}
          origin={route.origin}
          project={route.project}
          row={route.row}
        />
      );
  }
}

export function App({ path }: { path: string }) {
  const fleet = useFleet();
  const route = routeOf(path);
  // Until the kept Macs are read, a launch on Pair draws the list loading, so Pair never shows first.
  const [launching, setLaunching] = useState(true);
  useEffect(() => {
    void start();
    // The app opens on the list he last stood on; `/` is where iOS launches it.
    if (route.screen === "home" && launchList === "/jobs") go("/jobs", true);
  }, []);
  useEffect(() => {
    if (!fleet.loaded) return;
    setLaunching(false);
    if (
      launching &&
      route.screen === "pair" &&
      keptPair(
        route,
        fleet.macs.map((mac) => mac.machine.origin),
      )
    )
      go(launchList, true);
    else if (fleet.macs.length === 0 && route.screen !== "pair") go("/pair", true);
    else if (fleet.macs.length > 0 && !subscribed) {
      subscribed = true;
      void subscribe(fleet.macs.map((mac) => mac.machine)).catch(() => undefined);
    }
  }, [
    fleet.loaded,
    fleet.macs.length,
    route.screen,
  ]);
  return (
    <main className="pk-app" aria-label="Armada">
      <Screen
        route={
          launching && route.screen === "pair"
            ? {
                screen: launchList === "/jobs" ? "jobs" : "home",
              }
            : route
        }
      />
    </main>
  );
}

export function Root() {
  return <App path={usePath()} />;
}
