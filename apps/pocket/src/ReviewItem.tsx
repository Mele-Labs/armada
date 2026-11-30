// One item of To review, drawn in the form it asks in and answered in place, with no Job to open. The frame is the Band
// card's: the kind's tile, what it asks and where it stands, then the Job it comes from and why it stands there. Under it
// is the form: an artifact's parts, a plan, a draft, a Ready to try card, options, a to do, a command or a press.
//
// **A new form is one case of `Form`**, read off the item's `kind` and `answer`, so a field another form needs slots in
// there and nowhere else. An artifact's parts answer as the Job's own screen answers them (`ArtifactParts`), since a pick
// of takes has no form in `answer_items`; every other Approve goes through `answer_items`.

import { useEffect, useState } from "react";
import {
  AppWindow,
  Box,
  ChevronDown,
  ChevronRight,
  CircleCheck,
  CircleHelp,
  CircleX,
  FileText,
  Flag,
  GitMerge,
  GitPullRequest,
  Layers,
  ListChecks,
  LoaderCircle,
  Play,
  RefreshCw,
  Rocket,
  ScrollText,
  SquareCheck,
  Sparkles,
  SquareTerminal,
  type LucideIcon,
} from "lucide-react";
import { Button } from "./kit/components/primitives/Button/Button";
import { Textarea } from "./kit/components/primitives/Textarea/Textarea";
import { Tooltip } from "./kit/components/primitives/Tooltip/Tooltip";
import {
  AskBox,
  BandHead,
  revisionSaid,
  useAsk,
  Well,
  type BandFacts,
} from "./kit/components/compositions/BandCard/BandCard";
import { DraftText } from "./kit/components/compositions/SessionThread/DraftRow";
import { PlanCard } from "./kit/components/compositions/SessionThread/SessionThread";
import type { PreviewOffers, ThreadReadyToTry, ToReviewItem, ToReviewKind } from "./wire";

import { ArtifactParts, PictureBox } from "./Artifact";
import { answersItself, ItemForm, Read } from "./ItemForm";
import { WithKeptStyles } from "./keptStyles";
import { useArtifacts, partsOf } from "./artifacts";
import { OnMac, PressCard, WaitingAsk } from "./cards";
import type { Mac } from "./fleet";
import { actsOn, attempt, useJob } from "./jobState";
import { TryCard, useTryCards } from "./ReadyToTry";
import { builtOf, builtSaid, readOffers, useOffers, type Built } from "./offers";
import { refreshEnded, refreshPreview, useRefreshing } from "./refresh";
import { artifactPath, documentPath, go, jobPath, sketchPath } from "./router";
import { approvalOf, draftsOf, sessionOfThread, sketchOf } from "./thread";
import { answersOn, readList, settle, type Entry } from "./reviewList";
import { Trouble } from "./ui";

/** Each kind's glyph and the word its tooltip names it by. */
const KINDS: Record<
  ToReviewKind,
  {
    glyph: LucideIcon;
    said: string;
  }
> = {
  plan: {
    glyph: ListChecks,
    said: "Plan",
  },
  sketch: {
    glyph: Layers,
    said: "Sketch",
  },
  document: {
    glyph: ScrollText,
    said: "Page",
  },
  draft: {
    glyph: FileText,
    said: "Draft",
  },
  ready_to_try: {
    glyph: Rocket,
    said: "Ready to try",
  },
  clash: {
    glyph: GitMerge,
    said: "Clash",
  },
  goal_met: {
    glyph: Flag,
    said: "Goal met",
  },
  question: {
    glyph: CircleHelp,
    said: "Question",
  },
  to_do: {
    glyph: SquareCheck,
    said: "To do",
  },
  walk: {
    glyph: AppWindow,
    said: "Walk",
  },
  command: {
    glyph: SquareTerminal,
    said: "Command",
  },
  pull_request: {
    glyph: GitPullRequest,
    said: "Pull request",
  },
  restart: {
    glyph: RefreshCw,
    said: "Restart",
  },
  done: {
    glyph: CircleCheck,
    said: "Done",
  },
};

/** The frame's head where the form draws none: the kind's tile and what the item asks. */
function FrameHead({ item }: { item: ToReviewItem }) {
  const { glyph: Glyph, said } = KINDS[item.kind];
  return (
    <div className="pk-bc__head" data-stand="asking">
      <div className="pk-bc__top">
        <Tooltip label={item.row.glyph.said === item.row.text ? said : item.row.glyph.said}>
          <span
            className="pk-bc__tile pk-rv__tile"
            data-kind={item.kind}
            role="img"
            aria-label={said}
          >
            <Glyph size={16} strokeWidth={2} aria-hidden />
          </span>
        </Tooltip>
        <span className="pk-bc__title">{item.row.text}</span>
      </div>
    </div>
  );
}

type Said = (says: string) => void;

/** What every form is handed: the item, its Mac, a key for what is typed, and where a refusal's sentence goes. */
type FormProps = {
  mac: Mac;
  item: ToReviewItem;
  keep: string;
  onSaid: Said;
  /** The item's form holds takes, which are its options: the plain options are not drawn. */
  takes?: boolean;
};

/** Runs an answer, says its refusal, and answers whether it went. */
const tried = async (act: () => Promise<void>, mac: Mac, onSaid: Said): Promise<boolean> => {
  onSaid("");
  const refused = await attempt(act, mac.machine);
  if (refused !== null) onSaid(refused);
  return refused === null;
};

/** Approve and Ask for changes, sent through `answer_items` for the item's Job. */
function Verdict({
  mac,
  item,
  keep,
  onSaid,
  open,
}: FormProps & {
  open?: () => void;
}) {
  const ask = useAsk(keep, true);
  const answers = answersOn(mac.machine);
  const send = (how: "approve" | "send_back", note?: string) =>
    void tried(
      () =>
        answers.answerItems({
          items: [
            {
              session_id: item.job.id,
              item: item.row.id,
              how,
              ...(note === undefined || note === ""
                ? {}
                : {
                    notes: [
                      {
                        text: note,
                      },
                    ],
                  }),
            },
          ],
        }),
      mac,
      onSaid,
    );
  if (ask.noting) return <AskBox ask={ask} onSend={(note) => send("send_back", note)} />;
  return (
    <div className="pk-bc__acts">
      <Tooltip label="Approve it as it stands">
        <button
          type="button"
          className="pk-bc__act"
          data-kind="approve"
          onClick={() => send("approve")}
        >
          Approve
        </button>
      </Tooltip>
      <Tooltip label="Send it back with a note">
        <button type="button" className="pk-bc__act" data-kind="secondary" onClick={ask.open}>
          Ask for changes
        </button>
      </Tooltip>
      {open === undefined ? null : (
        <span className="pk-bc__rest">
          <OpenAct open={open} />
        </span>
      )}
    </div>
  );
}

/** Open, which reads it on its own screen. */
function OpenAct({ open }: { open: () => void }) {
  return (
    <Tooltip label="Read it on its own">
      <button type="button" className="pk-bc__act" data-kind="ghost" onClick={open}>
        Open
      </button>
    </Tooltip>
  );
}

/** A sketch, a page or a draft of parts: its band, then every part, each answered on its own. */
function ArtifactForm(props: FormProps) {
  const { mac, item, keep } = props;
  const [read, rereadArtifacts] = useArtifacts(mac.machine, item.job.id);
  // Kept by id once found: an artifact his last answer settled no longer names the item.
  const [found, setFound] = useState<string | undefined>(undefined);
  const artifact =
    read.artifacts?.find((one) => one.item === item.row.id) ??
    (found === undefined ? undefined : read.artifacts?.find((one) => one.id === found));
  const asks = artifact?.item === item.row.id;
  useEffect(() => {
    if (artifact !== undefined) setFound(artifact.id);
  }, [
    artifact?.id,
  ]);
  // His answer settled it, so the row leaves at once, as every answered item does.
  useEffect(() => {
    if (artifact !== undefined && !asks) settle(mac.machine.origin, item.job.id, item.row.id);
  }, [
    artifact?.id,
    asks,
  ]);
  const reread = () => {
    rereadArtifacts();
    void readList(mac.machine);
  };
  if (read.artifacts === undefined)
    return <div className="pk-rv__wait pk-skeleton" aria-hidden="true" />;
  if (artifact === undefined || partsOf(artifact).length === 0) {
    const act = item.row.act;
    const open =
      act.kind === "open_sketch"
        ? sketchPath(mac.machine.origin, item.job.id, act.title)
        : act.kind === "open_document"
          ? documentPath(mac.machine.origin, item.job.id, act.path)
          : undefined;
    return (
      <>
        <FrameHead item={item} />
        {item.kind === "sketch" ? <LoneSketch {...props} /> : null}
        {item.kind === "draft" ? (
          <DraftForm {...props} />
        ) : (
          <Verdict
            {...props}
            {...(open === undefined
              ? {}
              : {
                  open: () => go(open),
                })}
          />
        )}
      </>
    );
  }
  const last = artifact.revisions[artifact.revisions.length - 1];
  const facts: BandFacts = {
    form: artifact.form,
    title: artifact.title,
    stand: "asking",
    ...(last === undefined
      ? {}
      : {
          revision: {
            number: last.number,
            said: revisionSaid(last.number, last.by, last.at),
          },
        }),
    forLine: artifact.for_line,
  };
  return (
    <>
      <BandHead facts={facts} />
      <div className="pk-rv__parts">
        <ArtifactParts
          machine={mac.machine}
          id={item.job.id}
          artifact={artifact}
          keep={keep}
          reread={reread}
        />
      </div>
      <div className="pk-bc__acts" data-end>
        <OpenAct open={() => go(artifactPath(mac.machine.origin, item.job.id, artifact.id))} />
      </div>
    </>
  );
}

/** A sketch of no parts is the drawing its thread holds, which a press opens on its own. */
function LoneSketch({ mac, item }: FormProps) {
  const [read] = useJob(mac.machine, item.job.id);
  const session = read.thread === undefined ? undefined : sessionOfThread(read.thread);
  const drawn = session === undefined ? undefined : sketchOf(session, item.row.id);
  if (drawn === undefined) return null;
  return (
    <WithKeptStyles machine={mac.machine}>
      <PictureBox
        picture={{
          id: item.row.id,
          title: drawn.title,
          scene: drawn.scene,
        }}
        onOpen={() => go(sketchPath(mac.machine.origin, item.job.id, item.row.id))}
      />
    </WithKeptStyles>
  );
}

/** A draft with no parts is the text the thread's row proposed. */
function DraftForm(props: FormProps) {
  const { mac, item } = props;
  const [read] = useJob(mac.machine, item.job.id);
  const session = read.thread === undefined ? undefined : sessionOfThread(read.thread);
  const draft =
    session === undefined
      ? undefined
      : draftsOf(session).find((one) => `draft:${one.id}` === item.row.id);
  return (
    <>
      {draft === undefined ? null : (
        <Well>
          <DraftText text={draft.text} />
        </Well>
      )}
      <Verdict {...props} />
    </>
  );
}

/** A plan, drawn as the thread draws it, approved or sent back with a note. */
function PlanForm(props: FormProps) {
  const { mac, item, onSaid } = props;
  const [read] = useJob(mac.machine, item.job.id);
  const session = read.thread === undefined ? undefined : sessionOfThread(read.thread);
  const approval =
    session === undefined
      ? undefined
      : approvalOf(
          session,
          () =>
            void tried(
              () =>
                answersOn(mac.machine).answerItems({
                  items: [
                    {
                      session_id: item.job.id,
                      item: item.row.id,
                      how: "approve",
                    },
                  ],
                }),
              mac,
              onSaid,
            ),
        );
  if (approval === undefined) return <Verdict {...props} />;
  return (
    <>
      <PlanCard
        approval={{
          ...approval,
          taskText: true,
        }}
      />
      <Verdict {...props} />
    </>
  );
}

/** Each open Ready to try card the item holds, as the Job's own card draws and answers it. */
function TryForm({
  mac,
  item,
  bare = false,
}: FormProps & {
  bare?: boolean;
}) {
  const [cards, reread] = useTryCards(mac.machine, item.job.id, true);
  return <TryCards mac={mac} item={item} cards={cards} reread={reread} bare={bare} />;
}

/** The Job's open cards this item asks about, matched on branch and tip. */
function heldOf(item: ToReviewItem, cards: readonly ThreadReadyToTry[]): ThreadReadyToTry[] {
  const wanted = item.answer.op === "answer_ready_to_try" ? item.answer.cards : [];
  return cards.filter((card) =>
    wanted.some((one) => one.branch === card.branch && one.tip === card.tip),
  );
}

function TryCards({
  mac,
  item,
  cards,
  reread,
  bare,
}: {
  mac: Mac;
  item: ToReviewItem;
  cards: readonly ThreadReadyToTry[] | undefined;
  reread: () => void;
  bare: boolean;
}) {
  if (cards === undefined) return <div className="pk-rv__wait pk-skeleton" aria-hidden="true" />;
  return (
    <>
      {heldOf(item, cards).map((card) => (
        <TryCard
          key={card.id}
          machine={mac.machine}
          id={item.job.id}
          card={card}
          reread={reread}
          bare={bare}
        />
      ))}
    </>
  );
}

/** A choice, his words, or both, through `answer_waiting`. */
function AskForm({ mac, item, keep, onSaid, takes }: FormProps) {
  const act = item.row.act;
  const choices =
    act.kind === "answer" && takes !== true
      ? act.options.map((option, choice) => ({
          label: option.label,
          ...(option.description === undefined
            ? {}
            : {
                description: option.description,
              }),
          choice,
        }))
      : [];
  return (
    <WaitingAsk
      text={item.row.text}
      choices={choices}
      words={act.kind === "answer" ? act.other : true}
      keep={keep}
      headed
      answer={(given) =>
        tried(
          () =>
            answersOn(mac.machine).answerWaiting({
              session_id: item.job.id,
              item_id: item.row.id,
              ...given,
            }),
          mac,
          onSaid,
        )
      }
    />
  );
}

/** Something he does on his side, then marks done with a note if he has one. */
function DoneForm({ mac, item, keep, onSaid }: FormProps) {
  const [note, setNote] = useState("");
  const steps =
    item.row.act.kind === "done"
      ? (item.row.act.steps ?? [])
      : item.row.act.kind === "steps"
        ? item.row.act.steps
        : [];
  return (
    <div className="pk-ask" role="group" aria-label={item.row.text}>
      {steps.length === 0 ? null : (
        <ol className="pk-rv__steps">
          {steps.map((step) => (
            <li key={step}>{step}</li>
          ))}
        </ol>
      )}
      <Textarea
        keep={`${keep}:note`}
        rows={1}
        aria-label="Note"
        placeholder="Note"
        value={note}
        onChange={(event) => setNote(event.target.value)}
      />
      <div className="pk-bc__acts">
        <Tooltip label="Tell the Job it is done">
          <button
            type="button"
            className="pk-bc__act"
            data-kind="approve"
            onClick={() =>
              void tried(
                () =>
                  answersOn(mac.machine).doneWaiting({
                    session_id: item.job.id,
                    item_id: item.row.id,
                    ...(note.trim() === ""
                      ? {}
                      : {
                          note: note.trim(),
                        }),
                  }),
                mac,
                onSaid,
              ).then((went) => went && setNote(""))
            }
          >
            Done
          </button>
        </Tooltip>
      </div>
    </div>
  );
}

/** A Job held on its start card: Start begins it. */
function BeginForm({ mac, item, onSaid }: FormProps) {
  const session = item.answer.op === "begin_session" ? item.answer.session_id : item.job.id;
  return (
    <div className="pk-bc__acts">
      <Tooltip label="Start the Job as it was held">
        <button
          type="button"
          className="pk-bc__act"
          data-kind="approve"
          onClick={() =>
            void tried(
              () =>
                actsOn(mac.machine, () => void readList(mac.machine))
                  .begin({
                    session_id: session,
                  })
                  .then(() => settle(mac.machine.origin, item.job.id, item.row.id)),
              mac,
              onSaid,
            )
          }
        >
          <Play size={14} aria-hidden="true" />
          Start
        </button>
      </Tooltip>
      <span className="pk-bc__rest">
        <Tooltip label="Open its start card">
          <button
            type="button"
            className="pk-bc__act"
            data-kind="ghost"
            onClick={() => go(jobPath(mac.machine.origin, session))}
          >
            Open
          </button>
        </Tooltip>
      </span>
    </div>
  );
}

/** A command to run on the Mac from here. One meant for another Mac is said, and run there. */
function RunForm({
  mac,
  item,
  onSaid,
  command,
}: Omit<FormProps, "keep"> & {
  command: string;
}) {
  const [going, setGoing] = useState(false);
  return (
    <>
      <code className="pk-card__command">{command}</code>
      <div className="pk-bc__acts">
        {item.row.on === undefined ? (
          <Tooltip label="Run it on the Mac">
            <button
              type="button"
              className="pk-bc__act"
              data-kind="approve"
              disabled={going}
              onClick={() => {
                setGoing(true);
                void tried(
                  () =>
                    actsOn(mac.machine, () => void readList(mac.machine)).run({
                      session_id: item.job.id,
                      command,
                    }),
                  mac,
                  onSaid,
                ).finally(() => setGoing(false));
              }}
            >
              <Play size={14} aria-hidden="true" />
              Run
            </button>
          </Tooltip>
        ) : (
          <span className="pk-rv__on">Runs on {item.row.on}</span>
        )}
      </div>
    </>
  );
}

/** No operation answers it: the row's act is the press. */
function PressForm({ mac, item, onSaid }: FormProps) {
  const act = item.row.act;
  switch (act.kind) {
    case "run":
      return (
        <RunForm
          {...{
            mac,
            item,
            onSaid,
          }}
          command={act.command}
        />
      );
    case "steps":
      return (
        <>
          <ol className="pk-rv__steps">
            {act.steps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ol>
          {act.command === undefined ? null : (
            <code className="pk-card__command">{act.command}</code>
          )}
        </>
      );
    case "restart":
      return <RestartAct mac={mac} label={act.label} onSaid={onSaid} />;
    case "open_job":
      return (
        <PressCard text={item.row.text} open={() => go(jobPath(mac.machine.origin, act.id))} />
      );
    case "approve_pr":
      return <OnMac text={`Pull request ${act.target}`} />;
    default:
      return <OnMac text={item.row.text} />;
  }
}

/** A Job's restart onto the preview: it says Refreshing from the press until the build holds what was ready. */
function RestartAct({ mac, label, onSaid }: { mac: Mac; label: string; onSaid: Said }) {
  const going = useRefreshing(mac.machine.origin);
  return (
    <div className="pk-choices" role="group" aria-label="Options">
      <Button
        variant="primary"
        disabled={going}
        onClick={() => void tried(() => refreshPreview(mac.machine), mac, onSaid)}
      >
        <RefreshCw size={14} aria-hidden="true" className={going ? "pk-spin" : undefined} />
        {going ? "Refreshing" : label}
      </Button>
    </div>
  );
}

/** An Operator's card: its options, the first the Operator's pick, each answering it with `operator_answer`. */
function OperatorForm({ mac, item, onSaid, takes }: FormProps) {
  const act = item.row.act;
  const options = act.kind === "answer" ? act.options : [];
  const id = item.answer.op === "operator_answer" ? item.answer.id : "";
  return (
    <>
      {item.form === undefined && item.read !== undefined ? <Read text={item.read} /> : null}
      {takes === true || options.length === 0 ? null : (
        <div className="pk-choices" role="group" aria-label="Options">
          {options.map((option, at) => {
            const button = (
              <Button
                key={option.label}
                variant="secondary"
                onClick={() =>
                  void tried(
                    () =>
                      answersOn(mac.machine).operatorAnswer(
                        {
                          id,
                          answer: "yes",
                          option: option.label,
                        },
                        item.job.id,
                      ),
                    mac,
                    onSaid,
                  )
                }
              >
                <span className="pk-choice__words">
                  {at === 0 ? (
                    <span className="pk-rv__pick" role="img" aria-label="Operator's pick">
                      <Sparkles size={14} aria-hidden="true" />
                    </span>
                  ) : null}
                  {option.label}
                  {option.description === undefined ? null : (
                    <span className="pk-choice__says">{option.description}</span>
                  )}
                </span>
              </Button>
            );
            return at === 0 ? (
              <Tooltip key={option.label} label="The Operator's pick">
                {button}
              </Tooltip>
            ) : (
              button
            );
          })}
        </div>
      )}
    </>
  );
}

/** The form an item asks in, by its kind and the operation that answers it. */
function PlainForm(props: FormProps) {
  const { item } = props;
  switch (item.answer.op) {
    case "operator_answer":
      return <OperatorForm {...props} />;
    case "answer_items":
      switch (item.kind) {
        case "plan":
          return <PlanForm {...props} />;
        case "sketch":
        case "document":
        case "draft":
          return item.form === undefined ? <ArtifactForm {...props} /> : <Verdict {...props} />;
        case "walk":
          return (
            <>
              <OnMac text={item.row.text} />
              <Verdict {...props} />
            </>
          );
        default:
          return <Verdict {...props} />;
      }
    case "answer_waiting":
      return <AskForm {...props} />;
    case "answer_ready_to_try":
      return <TryForm {...props} />;
    case "done_waiting":
      return <DoneForm {...props} />;
    case "begin_session":
      return <BeginForm {...props} />;
    case "dismiss_waiting":
      return item.kind === "done" ? <EndForm {...props} /> : null;
    case "press":
      return <PressForm {...props} />;
  }
}

/**
 * The item's form first where it has one, then the plain form under it, so the options keep working. Takes are the
 * options, so the plain ones are not drawn; a part that answers on its own is the answer to an item the Job answers
 * with a verdict, so no second Approve is drawn under it.
 */
function Form(props: FormProps) {
  const { item } = props;
  const form = item.form;
  if (form === undefined) return <PlainForm {...props} />;
  const alone = item.answer.op === "answer_items" && answersItself(form.part);
  return (
    <>
      <ItemForm mac={props.mac} item={item} form={form} keep={props.keep} onSaid={props.onSaid} />
      {alone ? null : <PlainForm {...props} takes={form.part.kind === "takes"} />}
    </>
  );
}

/** A Job that says it is done: End job closes it, as the Jobs list's End job does. */
function EndForm({ mac, item, onSaid }: FormProps) {
  return (
    <div className="pk-bc__acts">
      <Tooltip label="End the Job">
        <button
          type="button"
          className="pk-bc__act"
          data-kind="approve"
          onClick={() =>
            void tried(
              () =>
                answersOn(mac.machine).close({
                  session_id: item.job.id,
                }),
              mac,
              onSaid,
            )
          }
        >
          End job
        </button>
      </Tooltip>
    </div>
  );
}

/** The forms whose own head names what they ask, so the frame draws no title over them. */
const HEADED = (item: ToReviewItem) =>
  item.form === undefined &&
  item.answer.op === "answer_items" &&
  (item.kind === "sketch" || item.kind === "document" || item.kind === "draft");

/** Dismiss, where Fleet takes one for the row. */
function DismissAct({ mac, item, onSaid }: FormProps) {
  if (item.row.dismiss === "none") return null;
  return (
    <Tooltip
      label={
        item.row.dismiss === "skip"
          ? "Skip it; the Job is told nothing"
          : "Put it away with no answer"
      }
    >
      <button
        type="button"
        className="pk-bc__act"
        data-kind="ghost"
        onClick={() =>
          void tried(
            () =>
              answersOn(mac.machine).dismissWaiting({
                session_id: item.job.id,
                item_id: item.row.id,
                ...(item.row.dismiss === "not_a_question"
                  ? {
                      misread: true,
                    }
                  : {}),
              }),
            mac,
            onSaid,
          )
        }
      >
        {item.row.dismiss === "skip" ? "Skip" : "Dismiss"}
      </button>
    </Tooltip>
  );
}

/**
 * The Job an item comes from, across the card's top: its title, its Mac where several are paired, and what it is doing,
 * else what it last said, else what it has done so far, as its row in the Jobs list says. A press opens the Job.
 */
export function JobBar({ mac, item, several }: { mac: Mac; item: ToReviewItem; several: boolean }) {
  const now = mac.live.find((one) => one.id === item.job.id)?.now ?? "";
  const macName = mac.machine.name || new URL(mac.machine.origin).hostname;
  return (
    <Tooltip label="Open the Job">
      <button
        type="button"
        className="pk-rv__jobbar"
        aria-label={`Open ${item.job.title}`}
        onClick={() => go(jobPath(mac.machine.origin, item.job.id))}
      >
        <span className="pk-rv__jobline">
          <Box size={14} aria-hidden="true" />
          <span className="pk-rv__jobtitle">{item.job.title}</span>
          {several ? <span className="pk-rv__mac">{macName}</span> : null}
          <ChevronRight size={14} aria-hidden="true" />
        </span>
        {now === "" ? null : <span className="pk-rv__now">{now}</span>}
      </button>
    </Tooltip>
  );
}

/**
 * Every Job ready to try, in one card: one preview build holds them all, so they are tried together. Each Job is a row
 * under its Job bar, answered on its own.
 */
export function ReadyToTryAll({
  entries,
  several,
}: {
  entries: readonly Entry[];
  several: boolean;
}) {
  const macs = entries
    .map(({ mac }) => mac)
    .filter(
      (mac, at, all) => all.findIndex((one) => one.machine.origin === mac.machine.origin) === at,
    );
  const offers = useOffers(macs.map((mac) => mac.machine));
  const builtFor = ({ mac, item }: Entry) =>
    builtOf(offers[mac.machine.origin], branchOf(item), false)?.built;
  // The Macs whose preview lacks a branch that is checked and ready: Refresh preview brings each in.
  const stale = macs.filter((mac) =>
    entries.some((entry) => entry.mac === mac && builtFor(entry) === "not_in"),
  );
  // A Mac restarting says so on the band, whoever pressed Refresh.
  const restarting = macs.filter((mac) => offers[mac.machine.origin]?.restarting === true);
  // A Mac whose build holds what was ready has finished its Refresh.
  const held = macs
    .filter((mac) => !stale.includes(mac) && !restarting.includes(mac))
    .map((mac) => mac.machine.origin);
  useEffect(
    () => held.forEach(refreshEnded),
    [
      held.join(" "),
    ],
  );
  return (
    <section className="pk-try pk-rv-try" aria-label="Ready to try">
      <header className="pk-try__band">
        <span className="pk-try__chip">Ready to try</span>
        {macs
          .filter((mac) => stale.includes(mac) || restarting.includes(mac))
          .map((mac) => (
            <RefreshAct
              key={mac.machine.origin}
              mac={mac}
              several={several}
              restarting={restarting.includes(mac)}
            />
          ))}
      </header>
      <ul className="pk-rv-try__jobs">
        {entries.map((entry) => (
          <TryRow
            key={`${entry.mac.machine.origin} ${entry.item.job.id} ${entry.item.row.id}`}
            mac={entry.mac}
            item={entry.item}
            several={several}
            offers={offers[entry.mac.machine.origin]}
          />
        ))}
      </ul>
    </section>
  );
}

/** The branch a Ready to try item asks about: its first card's. */
const branchOf = (item: ToReviewItem): string =>
  item.answer.op === "answer_ready_to_try" ? (item.answer.cards[0]?.branch ?? "") : "";

/** Refresh preview on one Mac, from the card's band, saying Refreshing until Fleet has taken it. */
function RefreshAct({
  mac,
  several,
  restarting,
}: {
  mac: Mac;
  several: boolean;
  restarting: boolean;
}) {
  const going = useRefreshing(mac.machine.origin) || restarting;
  const [says, setSays] = useState("");
  const name = mac.machine.name || new URL(mac.machine.origin).hostname;
  return (
    <span className="pk-rv-try__refresh">
      {says === "" ? null : <span className="pk-rv-try__says">{says}</span>}
      <Tooltip label="Build the preview with every ready branch">
        <button
          type="button"
          className="pk-bc__act"
          data-kind="approve"
          disabled={going}
          onClick={() => {
            setSays("");
            void attempt(() => refreshPreview(mac.machine), mac.machine).then((refused) => {
              if (refused !== null) setSays(refused);
              void readOffers(mac.machine);
            });
          }}
        >
          <RefreshCw size={14} aria-hidden="true" className={going ? "pk-spin" : undefined} />
          {going ? "Refreshing" : several ? `Refresh preview on ${name}` : "Refresh preview"}
        </button>
      </Tooltip>
    </span>
  );
}

/** Each state's glyph, as native's Jobs list marks it. */
const BUILT_GLYPH: Record<Built, LucideIcon> = {
  in: CircleCheck,
  not_in: RefreshCw,
  building: LoaderCircle,
  checking: LoaderCircle,
  off: CircleX,
};

/** The state's word on the row; the tooltip says the sentence. */
const BUILT_WORD: Record<Built, string> = {
  in: "In preview",
  not_in: "Not in preview",
  building: "Building",
  checking: "Checking",
  off: "Off the list",
};

/** One Job of the Ready to try card: its title, what it holds, and where it stands against the preview, opened to answer. */
function TryRow({
  mac,
  item,
  several,
  offers,
}: {
  mac: Mac;
  item: ToReviewItem;
  several: boolean;
  offers: PreviewOffers | undefined;
}) {
  const [open, setOpen] = useState(false);
  const [cards, rereadCards] = useTryCards(mac.machine, item.job.id, true);
  // A card calls this once Fleet took his answer, so the row leaves at once.
  const reread = () => {
    rereadCards();
    settle(mac.machine.origin, item.job.id, item.row.id);
    void readList(mac.machine);
  };
  const held = heldOf(item, cards ?? []);
  const about = held.map((card) => card.about).join(" · ");
  const state = builtOf(
    offers,
    branchOf(item),
    held.some((card) => card.in_build),
  );
  const Chevron = open ? ChevronDown : ChevronRight;
  const Glyph = state === undefined ? undefined : BUILT_GLYPH[state.built];
  return (
    <li className="pk-rv-try__job" data-open={open || undefined}>
      <button
        type="button"
        className="pk-rv-try__row"
        aria-expanded={open}
        aria-label={item.job.title}
        onClick={() => setOpen(!open)}
      >
        <Chevron size={14} aria-hidden="true" />
        <span className="pk-rv-try__title">{item.job.title}</span>
        {open || about === "" ? null : <span className="pk-rv-try__about">{about}</span>}
      </button>
      {state === undefined || Glyph === undefined ? null : (
        <Tooltip label={builtSaid(state.built, state.why)}>
          <span className="pk-rv-try__built" data-built={state.built}>
            <Glyph size={14} aria-hidden="true" />
            {BUILT_WORD[state.built]}
          </span>
        </Tooltip>
      )}
      {open ? (
        <div className="pk-rv-try__detail">
          {state === undefined ? null : (
            <p className="pk-rv-try__said" data-built={state.built}>
              {builtSaid(state.built, state.why)}
            </p>
          )}
          <JobBar mac={mac} item={item} several={several} />
          <TryCards mac={mac} item={item} cards={cards} reread={reread} bare />
        </div>
      ) : null}
    </li>
  );
}

/** What the Operator read in the item and the option it would pick, as native's review sheet draws it. */
function OperatorNote({ read, pick }: { read: string; pick: string }) {
  return (
    <div className="pk-rv__operator" role="group" aria-label="Operator">
      <span className="pk-rv__operator-head">
        <Sparkles size={14} aria-hidden="true" />
        Operator
      </span>
      <p>{read}</p>
      {pick.trim() === "" ? null : <p>{`Would pick: ${pick}`}</p>}
    </div>
  );
}

export function ReviewItem({
  mac,
  item,
  several,
}: {
  mac: Mac;
  item: ToReviewItem;
  several: boolean;
}) {
  const [says, setSays] = useState("");
  const keep = `pocket:${mac.machine.origin}:${item.job.id}:review:${item.row.id}`;
  const props: FormProps = {
    mac,
    item,
    keep,
    onSaid: setSays,
  };
  return (
    <li className="pk-rv-row">
      <article className="pk-bc pk-rv" data-kind={item.kind} aria-label={item.row.text}>
        <JobBar mac={mac} item={item} several={several} />
        {HEADED(item) ? null : <FrameHead item={item} />}
        {item.why === undefined ? null : <p className="pk-rv__why">{item.why}</p>}
        {item.operator_read === undefined ? null : <OperatorNote {...item.operator_read} />}
        <div className="pk-rv__body">
          <Form {...props} />
        </div>
        <div className="pk-rv__from">
          <span className="pk-bc__rest">
            <DismissAct {...props} />
          </span>
        </div>
        <Trouble says={says} />
      </article>
    </li>
  );
}
