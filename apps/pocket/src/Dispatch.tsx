// Dispatch: a line of text, the pictures and files attached, and a repository, sent to the Mac that serves that
// repository. With more than one Mac paired, each repository names its Mac.

import { useEffect, useState } from "react";
import {
  type ComposerMode,
  SessionComposer,
} from "./kit/components/compositions/SessionComposer/SessionComposer";
import { forgetKept } from "./kit/components/keep";

import { call, getJson, refusal } from "./client";
import { loadLists, start, useFleet } from "./fleet";
import type { DispatchBody, RepositoriesBody } from "./gateway";
import { effortsOf, useModels } from "./Job";
import type { Machine } from "./machines";
import { go } from "./router";
import { Band, Trouble } from "./ui";
import { uploadsOf } from "./uploads";

type Choice = {
  machine: Machine;
  repository: string;
};

const KEEP = "pocket:dispatch";
const NONE: readonly never[] = [];
const NOBODY = () => undefined;

export function Dispatch() {
  const fleet = useFleet();
  const [choices, setChoices] = useState<Choice[]>([]);
  const [picked, setPicked] = useState<Choice | undefined>(undefined);
  const [trouble, setTrouble] = useState("");
  const [mode, setMode] = useState<ComposerMode>("auto");
  const [model, setModel] = useState<string | null>(null);
  const [effort, setEffort] = useState<string | null>(null);
  const models = useModels(picked?.machine);
  const paired = fleet.macs.filter((mac) => mac.paired);
  const several = fleet.macs.length > 1;
  useEffect(() => void start(), []);
  useEffect(() => {
    let gone = false;
    void Promise.all(
      paired.map((mac) =>
        getJson<RepositoriesBody>(mac.machine, "/api/repositories").then(
          (names) =>
            names.map((repository) => ({
              machine: mac.machine,
              repository,
            })),
          () => [],
        ),
      ),
    ).then((each) => {
      if (gone) return;
      const all = each.flat();
      setChoices(all);
      setPicked((was) => was ?? all[0]);
    });
    return () => {
      gone = true;
    };
  }, [
    paired.map((mac) => mac.machine.origin).join(" "),
  ]);
  // Resolving to false gives the box its words and files back, so a refusal loses nothing.
  const send = async (text: string, files: Parameters<typeof uploadsOf>[0]) => {
    if (picked === undefined) return false;
    setTrouble("");
    try {
      const attachments = await uploadsOf(files);
      const body: DispatchBody = {
        text: text.trim(),
        repository: picked.repository,
        mode,
        ...(model === null
          ? {}
          : {
              model,
            }),
        ...(effort === null
          ? {}
          : {
              effort,
            }),
        ...(attachments.length === 0
          ? {}
          : {
              attachments,
            }),
      };
      await call(picked.machine, "/api/sessions", {
        method: "POST",
        body,
      });
    } catch (why) {
      setTrouble(refusal(why, picked.machine));
      return false;
    }
    forgetKept(KEEP);
    void loadLists(picked.machine.origin);
    go("/");
    return true;
  };
  return (
    <section className="pk-screen" aria-label="Dispatch">
      <Band title="Dispatch" onBack={() => go("/")} back="Home" />
      <div className="pk-body">
        <div className="pk-choices" role="radiogroup" aria-label="Repository">
          {choices.map((choice) => (
            <button
              key={`${choice.machine.origin} ${choice.repository}`}
              role="radio"
              aria-checked={picked === choice}
              className="pk-choice"
              onClick={() => setPicked(choice)}
            >
              {choice.repository}
              {several ? <span className="pk-row__mac">{choice.machine.name}</span> : null}
            </button>
          ))}
        </div>
        <Trouble says={trouble} />
      </div>
      <div className="pk-dock">
        <SessionComposer
          compact
          slim
          sketchless
          enterBreaks
          working={false}
          label="Job"
          disabled={picked === undefined}
          mode={mode}
          onMode={setMode}
          model={model}
          effort={effort}
          {...(models === undefined
            ? {}
            : {
                defaultModel: models.session,
              })}
          models={models?.models ?? NONE}
          efforts={effortsOf(
            model === null
              ? {}
              : {
                  model,
                },
            models,
          )}
          onTune={(next) => {
            setModel(next.model);
            setEffort(next.effort);
          }}
          commands={NONE}
          taggable={NONE}
          tags={NONE}
          onTags={NOBODY}
          drawn={NONE}
          onDraw={NOBODY}
          onRemoveDrawn={NOBODY}
          draftKey={KEEP}
          onSend={(sent) => send(sent.text, sent.files)}
        />
      </div>
    </section>
  );
}
