// A lead on the phone, native's `jobs/lead.rs`: a Job the first mate started for one goal, split into phases. It opens as the
// first mate does: its goal, its phases (each landed, building with its tasks, or next), its talk, and a box to tell it
// anything. What he says here wins, and the lead tells the first mate. Picked 3 Dec 2026.

import { useEffect, useState } from "react";
import { Check, Clock, Layers, LoaderCircle } from "lucide-react";
import { SessionComposer } from "./kit/components/compositions/SessionComposer/SessionComposer";
import { Tooltip } from "./kit/components/primitives/Tooltip/Tooltip";
import type { SendSessionMessageBody } from "./wire";

import { call } from "./client";
import { saidOf } from "./firstMate";
import { loadLists, macOf, start, useFleet, type Mac } from "./fleet";
import type { PhonePhase } from "./gateway";
import { attempt, useJob } from "./jobState";
import { Bubbles } from "./Mate";
import { backToList } from "./router";
import { Back, Band, Trouble } from "./ui";

const NONE: readonly never[] = [];
const NOBODY = () => undefined;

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
  const machine = mac.machine;
  const [read, reread] = useJob(machine, id);
  const [says, setSays] = useState("");
  const listed = mac.live.find((one) => one.id === id);
  const title = listed?.title ?? read.thread?.session.title ?? "Lead";
  const lead = listed?.lead;
  const talk = read.thread === undefined ? [] : saidOf(read.thread.rows);
  return (
    <section className="pk-screen pk-lead" aria-label={title}>
      <header className="deck-band pk-band pk-lead-band">
        <Layers size={16} aria-hidden="true" />
        <h1 className="pk-band__title">{title}</h1>
        <Back label="Home" onClick={backToList} />
      </header>
      <div className="pk-body pk-mate-body">
        {lead === undefined ? null : (
          <>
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
          </>
        )}
        <Trouble says={read.error ?? says} />
        <Bubbles talk={talk.slice(-12)} ruled />
      </div>
      <div className="pk-dock">
        <SessionComposer
          bare
          compact
          slim
          sketchless
          enterBreaks
          label="Tell the lead"
          working={read.thread?.session.hosted?.turn.state === "working"}
          model={null}
          effort={null}
          models={NONE}
          efforts={NONE}
          onTune={NOBODY}
          commands={NONE}
          taggable={NONE}
          tags={NONE}
          onTags={NOBODY}
          drawn={NONE}
          onDraw={NOBODY}
          onRemoveDrawn={NOBODY}
          draftKey={`lead:talk:${id}`}
          onSend={async (sent) => {
            const body: SendSessionMessageBody = {
              session_id: id,
              text: sent.text.trim(),
            };
            setSays("");
            const refused = await attempt(async () => {
              await call(machine, "/api/sessions/message", {
                method: "POST",
                body,
              });
            }, machine);
            if (refused !== null) setSays(refused);
            reread();
            void loadLists(machine.origin);
            return refused === null;
          }}
        />
      </div>
    </section>
  );
}
