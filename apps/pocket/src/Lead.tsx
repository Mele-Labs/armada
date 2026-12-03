// A lead on the phone, native's `jobs/lead.rs`: a Job the first mate started for one goal, split into phases. It opens as the
// first mate does: its goal, its phases (each landed, building with its tasks, or next), its talk, and a box to tell it
// anything. What he says here wins, and the lead tells the first mate. Picked 3 Dec 2026.

import { useEffect } from "react";
import { Check, Clock, Layers, LoaderCircle } from "lucide-react";
import { Tooltip } from "./kit/components/primitives/Tooltip/Tooltip";

import { macOf, start, useFleet, type Mac } from "./fleet";
import type { PhonePhase } from "./gateway";
import { Thread } from "./Job";
import { backToList } from "./router";
import { Back, Band, Trouble } from "./ui";

const STEP = {
  landed: {
    Glyph: Check,
    bucket: "done",
    word: "landed",
  },
  building: {
    Glyph: LoaderCircle,
    bucket: "working",
    word: "building",
  },
  next: {
    Glyph: Clock,
    bucket: "waiting",
    word: "next",
  },
} as const;

function Step({
  state,
  name,
  strong,
}: {
  state: PhonePhase["state"];
  name: string;
  strong?: boolean;
}) {
  const { Glyph, bucket, word } = STEP[state];
  return (
    <span className="pk-phase__line" data-strong={strong || undefined}>
      <Tooltip label={`${name}, ${word}`}>
        <span className="pk-glyph" data-bucket={bucket} role="img" aria-label={`${name}, ${word}`}>
          <Glyph size={strong ? 16 : 14} aria-hidden="true" />
        </span>
      </Tooltip>
      <span className="pk-phase__name">{name}</span>
      <span className="pk-phase__word">{word}</span>
    </span>
  );
}

export function LeadView({ origin, id }: { origin: string; id: string }) {
  const fleet = useFleet();
  useEffect(() => {
    void start();
  }, []);
  const mac = fleet.macs.find((one) => one.machine.origin === origin) ?? macOf(origin);
  if (mac === undefined)
    return (
      <section className="pk-screen" aria-label="Lead">
        <Band title="" onBack={backToList} back="Home" />
        <div className="pk-body">
          <Trouble says={fleet.loaded ? "This phone is not paired with that Mac." : ""} />
        </div>
      </section>
    );
  return <Lead mac={mac} id={id} />;
}

function Lead({ mac, id }: { mac: Mac; id: string }) {
  const fleet = useFleet();
  const listed = mac.live.find((one) => one.id === id);
  const title = listed?.title ?? "Lead";
  const lead = listed?.lead;
  return (
    <section className="pk-screen pk-lead" aria-label={title}>
      <header className="deck-band pk-band pk-lead-band">
        <Layers size={16} aria-hidden="true" />
        <h1 className="pk-band__title">{title}</h1>
        <Back label="Home" onClick={backToList} />
      </header>
      <Thread
        machine={mac.machine}
        id={id}
        several={fleet.macs.length > 1}
        inside={{
          label: "Tell the lead",
          ...(lead === undefined
            ? {}
            : {
                above: (
                  <div className="pk-lead__top">
                    <p className="pk-lead__goal">{lead.goal}</p>
                    <section className="pk-phases" aria-label="Phases">
                      <h2 className="pk-mate-side__head">Phases</h2>
                      {lead.phases.length === 0 ? (
                        <p className="pk-record__quiet">Planning</p>
                      ) : (
                        <ol className="pk-phases__list">
                          {lead.phases.map((phase) => (
                            <li key={phase.title} className="pk-phase">
                              <Step state={phase.state} name={phase.title} strong />
                              {phase.state !== "building" || phase.tasks.length === 0 ? null : (
                                <ul className="pk-phase__tasks">
                                  {phase.tasks.map((task) => (
                                    <li key={task.title}>
                                      <Step state={task.state} name={task.title} />
                                    </li>
                                  ))}
                                </ul>
                              )}
                            </li>
                          ))}
                        </ol>
                      )}
                    </section>
                  </div>
                ),
              }),
        }}
      />
    </section>
  );
}
