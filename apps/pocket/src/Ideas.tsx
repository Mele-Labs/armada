// A project's ideas on the phone, native's Ideas tab sized for it: its ideas by stage in the order an idea moves, Done folded, and
// under them a field to type or say a new one. An idea opens to its page, read and not written, with its stage on a track and who
// moved it last. `docs/practices/protocol/projects.md`, *Ideas* and *Pages*.

import { useEffect, useRef, useState, type CSSProperties } from "react";
import { ChevronDown, ChevronRight, Mic, Plus } from "lucide-react";
import type { IdeaStage, ProjectPage } from "./wire";
import { BlockPage, type BlockWorld } from "./kit/components/compositions/BlockPage/BlockPage";
import { Button } from "./kit/components/primitives/Button/Button";
import { Skeleton } from "./kit/components/primitives/Skeleton/Skeleton";
import { Textarea } from "./kit/components/primitives/Textarea/Textarea";

import { dayOf } from "./blocks";
import { useRead } from "./firstMate";
import { macOf, start, useFleet } from "./fleet";
import {
  addIdea,
  byStage,
  movedOf,
  STAGE_NAMES,
  STAGES,
  stageSlug,
  useIdeas,
  useProject,
  type Idea,
} from "./ideaRows";
import { ideaPath, ideasPath, go } from "./router";
import { recognitionOf, saidOf, unheardOf, type Recognition } from "./speech";
import { Band, IconButton, Loading, Trouble } from "./ui";

/** A stage as a dot in its hue, with its name. */
function StageMark({ stage }: { stage: IdeaStage }) {
  return (
    <span
      className="pk-stage"
      style={
        {
          "--pk-stage": `var(--stage-${stageSlug(stage)})`,
        } as CSSProperties
      }
    >
      <span className="pk-stage__dot" aria-hidden="true" />
      {STAGE_NAMES[stage]}
    </span>
  );
}

/** The seven stages in a row, those up to the idea's filled in its hue. */
function StageTrack({ stage }: { stage: IdeaStage }) {
  const at = STAGES.indexOf(stage);
  return (
    <div
      className="pk-track"
      style={
        {
          "--pk-stage": `var(--stage-${stageSlug(stage)})`,
        } as CSSProperties
      }
    >
      <ol className="pk-track__steps" aria-label="Stages">
        {STAGES.map((one, place) => (
          <li
            key={one}
            className="pk-track__step"
            aria-label={STAGE_NAMES[one]}
            aria-current={place === at ? "step" : undefined}
            data-reached={place <= at || undefined}
          />
        ))}
      </ol>
      <StageMark stage={stage} />
    </div>
  );
}

function IdeaRow({ idea, onOpen }: { idea: Idea; onOpen: () => void }) {
  const moved = movedOf(idea.moved);
  return (
    <li>
      <button type="button" className="pk-idea" onClick={onOpen}>
        <span className="pk-idea__title">{idea.title}</span>
        <span className="pk-idea__line">
          <StageMark stage={idea.stage} />
          {idea.pulls.map((number) => (
            <span key={number} className="pk-idea__chip">{`#${String(number)}`}</span>
          ))}
          {moved === "" ? null : <span className="pk-idea__moved">{moved}</span>}
        </span>
      </button>
    </li>
  );
}

/** Where the voice goes: the text field's words, one phrase after another. */
function Voice({
  onHeard,
  onSays,
}: {
  onHeard: (said: string) => void;
  onSays: (says: string) => void;
}) {
  const Recognizer = recognitionOf();
  const [listening, setListening] = useState(false);
  const running = useRef<Recognition | undefined>(undefined);
  useEffect(() => () => running.current?.stop(), []);
  if (Recognizer === undefined) return null;
  const toggle = () => {
    if (running.current !== undefined) {
      running.current.stop();
      return;
    }
    const heard = new Recognizer();
    heard.lang = navigator.language;
    heard.interimResults = false;
    heard.continuous = false;
    heard.onresult = (event) => onHeard(saidOf(event));
    heard.onerror = (event) => onSays(unheardOf(event.error));
    heard.onend = () => {
      running.current = undefined;
      setListening(false);
    };
    running.current = heard;
    onSays("");
    setListening(true);
    try {
      heard.start();
    } catch {
      running.current = undefined;
      setListening(false);
      onSays(unheardOf(""));
    }
  };
  return (
    <IconButton label={listening ? "Stop listening" : "Say an idea"} onClick={toggle}>
      <Mic size={16} aria-hidden="true" data-listening={listening || undefined} />
    </IconButton>
  );
}

/** The field a new idea is typed or said in, and Add. The draft is kept with the project. */
function AddIdea({
  keep,
  disabled,
  onAdd,
}: {
  keep: string;
  disabled: boolean;
  onAdd: (title: string) => Promise<string | null>;
}) {
  const [text, setText] = useState("");
  const [says, setSays] = useState("");
  const [busy, setBusy] = useState(false);
  const send = () => {
    const title = text.trim();
    if (title === "" || busy || disabled) return;
    setBusy(true);
    setSays("");
    void onAdd(title).then((refused) => {
      setBusy(false);
      if (refused === null) setText("");
      else setSays(refused);
    });
  };
  return (
    <form
      className="pk-idea-add"
      onSubmit={(event) => {
        event.preventDefault();
        send();
      }}
    >
      <Trouble says={says} />
      <div className="pk-idea-add__row">
        <Textarea
          aria-label="New idea"
          placeholder={recognitionOf() === undefined ? "Type an idea" : "Say or type an idea"}
          rows={1}
          keep={keep}
          value={text}
          onChange={(event) => setText(event.currentTarget.value.replace(/\s*\n\s*/g, " "))}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault();
              send();
            }
          }}
        />
        <Voice
          onHeard={(said) => setText((was) => (was.trim() === "" ? said : `${was.trim()} ${said}`))}
          onSays={setSays}
        />
        <Button type="submit" variant="primary" disabled={text.trim() === "" || busy || disabled}>
          <Plus size={14} aria-hidden="true" />
          Add
        </Button>
      </div>
    </form>
  );
}

/** Finds the Mac the project is on. */
function useHome(origin: string) {
  const fleet = useFleet();
  useEffect(() => {
    void start();
  }, []);
  return {
    fleet,
    mac: fleet.macs.find((one) => one.machine.origin === origin) ?? macOf(origin),
  };
}

export function IdeasView({ origin, project: id }: { origin: string; project: string }) {
  const { fleet, mac } = useHome(origin);
  const machine = mac?.machine;
  const [read, hold] = useProject(machine, id);
  const ideas = useIdeas(read.project);
  const [doneOpen, setDoneOpen] = useState(false);
  const groups = byStage(ideas);
  const says =
    mac === undefined
      ? fleet.loaded
        ? "This phone is not paired with that Mac."
        : ""
      : (read.error ?? (read.missing === true ? "That Mac has no such project." : ""));
  return (
    <section className="pk-screen" aria-label="Ideas">
      <Band title="Ideas" onBack={() => go("/jobs")} back="Jobs" />
      {read.project === undefined ? null : <p className="pk-ideas-of">{read.project.name}</p>}
      <div className="pk-body pk-ideas">
        <Trouble says={says} />
        {read.project === undefined && says === "" ? <Loading /> : null}
        {groups.map(({ stage, ideas: held }) => {
          const folded = stage === "done" && !doneOpen;
          return (
            <section key={stage} className="pk-group" aria-label={STAGE_NAMES[stage]}>
              <h2 className="pk-group__head pk-ideas__head">
                {stage === "done" ? (
                  <button
                    type="button"
                    className="pk-ideas__fold"
                    aria-expanded={!folded}
                    onClick={() => setDoneOpen((was) => !was)}
                  >
                    {folded ? (
                      <ChevronRight size={14} aria-hidden="true" />
                    ) : (
                      <ChevronDown size={14} aria-hidden="true" />
                    )}
                    {STAGE_NAMES[stage]}
                  </button>
                ) : (
                  STAGE_NAMES[stage]
                )}
              </h2>
              {folded ? null : (
                <ul className="pk-ideas__list">
                  {held.map((idea) => (
                    <IdeaRow
                      key={idea.id}
                      idea={idea}
                      onOpen={() => go(ideaPath(origin, id, idea.id))}
                    />
                  ))}
                </ul>
              )}
            </section>
          );
        })}
      </div>
      {machine === undefined || read.project === undefined ? null : (
        <AddIdea
          keep={`pocket:${origin}:ideas:${id}:new`}
          disabled={false}
          onAdd={async (title) => {
            const added = await addIdea(machine, read.project!, title);
            if ("says" in added) return added.says;
            hold(added.projects);
            return null;
          }}
        />
      )}
    </section>
  );
}

export function IdeaView({
  origin,
  project: id,
  row,
}: {
  origin: string;
  project: string;
  row: string;
}) {
  const { fleet, mac } = useHome(origin);
  const machine = mac?.machine;
  const [read] = useProject(machine, id);
  const ideas = useIdeas(read.project);
  const idea = ideas.find((one) => one.id === row);
  const [page] = useRead<ProjectPage>(
    machine,
    idea?.page === true
      ? `/api/projects/${encodeURIComponent(id)}/pages/${encodeURIComponent(row)}`
      : undefined,
  );
  const moved = movedOf(idea?.moved);
  const says =
    mac === undefined
      ? fleet.loaded
        ? "This phone is not paired with that Mac."
        : ""
      : (read.error ??
        (read.missing === true
          ? "That Mac has no such project."
          : read.project !== undefined && idea === undefined
            ? "That project has no such idea."
            : ""));
  const world: BlockWorld | undefined =
    page.value === undefined
      ? undefined
      : {
          revision: page.value.page.revision,
          ...(read.project === undefined
            ? {}
            : {
                project: read.project.name,
              }),
          ...(dayOf(page.value.page.edited_at) === undefined
            ? {}
            : {
                when: dayOf(page.value.page.edited_at)!,
              }),
          live: false,
          votes: {},
          jobs: {},
        };
  return (
    <section className="pk-screen" aria-label="Idea">
      <Band title="Idea" onBack={() => go(ideasPath(origin, id))} back="Ideas" />
      <div className="pk-body pk-idea-page">
        <Trouble says={says} />
        {idea === undefined && says === "" ? <Loading /> : null}
        {idea === undefined ? null : (
          <>
            <h1 className="pk-idea-page__title">{idea.title}</h1>
            <StageTrack stage={idea.stage} />
            {moved === "" ? null : <p className="pk-idea-page__moved">{moved}</p>}
            <Trouble says={page.error ?? ""} />
            {idea.page && page.value === undefined && page.error === undefined ? (
              <div className="pk-idea-page__shapes" role="status" aria-label="Loading the page">
                <Skeleton width="60%" />
                <Skeleton />
                <Skeleton width="90%" />
                <Skeleton width="70%" />
              </div>
            ) : null}
            {page.value === undefined || world === undefined ? null : (
              <div className="pk-idea-page__doc">
                <BlockPage
                  document={page.value.document}
                  world={world}
                  onVote={() => Promise.resolve("A page of an idea takes no picks.")}
                />
              </div>
            )}
          </>
        )}
      </div>
    </section>
  );
}
