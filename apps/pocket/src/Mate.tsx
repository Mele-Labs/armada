// A project's first mate on the phone, native's `MateView` sized for it: Talk and Record at the top with the area chips under
// them; one item it brings at a time with its talk under it; its errands, the reminders he asked for and what it does on its
// own after them as plain text; the message box at the foot. `.armada/documents/first-mate-bridge.html`, 2 and 3 Dec 2026.

import { useEffect, useRef, useState } from "react";
import { Bot, CornerUpLeft, History, MessagesSquare, SlidersHorizontal } from "lucide-react";
import { SessionComposer } from "./kit/components/compositions/SessionComposer/SessionComposer";
import { Button } from "./kit/components/primitives/Button/Button";
import { Tooltip } from "./kit/components/primitives/Tooltip/Tooltip";
import { useKept } from "./kit/components/keep";
import type {
  Errands,
  FirstMateContract,
  FirstMateReminder,
  FirstMateReminders,
  FirstMateSwitchMode,
  FirstMateSwitchName,
  SendSessionMessageBody,
  WaitingItem,
} from "./wire";

import { call } from "./client";
import {
  aboutOf,
  accentOf,
  areasOf,
  broughtOf,
  LATER_ROUTE,
  mateName,
  mateRoute,
  plainReplies,
  readOf,
  saidOf,
  sorted,
  talkKey,
  useRead,
  type Talk,
} from "./firstMate";
import { itemOf, loadLists, macOf, start, useFleet, type Mac } from "./fleet";
import { attempt, useJob } from "./jobState";
import { StateGlyph } from "./JobList";
import type { Machine } from "./machines";
import { MateRecord } from "./MateRecord";
import { MateSprite } from "./MateSprite";
import { backToList, go, jobPath, mateSettingsPath } from "./router";
import { Back, Band, IconButton, Trouble } from "./ui";

const NONE: readonly never[] = [];
const NOBODY = () => undefined;

/** What it may do unasked, as the view names each, and each mode's word. Native's `render_rail`. */
export const SWITCH_NAMES: Record<FirstMateSwitchName, string> = {
  answer_simple_asks: "Answer simple asks",
  nudge_stuck_jobs: "Nudge stuck Jobs",
  fold_duplicate_work: "Fold duplicate work",
};
export const MODE_WORDS: Record<FirstMateSwitchMode, string> = {
  off: "Off",
  trial: "Try",
  acting: "On",
};

/** When a reminder comes: a daily one's time, else its next wake in local time, with the day where it is not today. */
function remindedAt(one: FirstMateReminder): string {
  if (one.daily === true && one.daily_at !== undefined) return `Daily ${one.daily_at}`;
  const at = new Date(one.next_at);
  if (Number.isNaN(at.getTime())) return one.next_at;
  const time = at.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
  return at.toDateString() === new Date().toDateString()
    ? time
    : `${at.toLocaleDateString([], {
        weekday: "short",
      })} ${time}`;
}

/** The first mate's header: its glyph and name in its colour, its settings, and back to the list. */
export function MateBand({
  name,
  accent,
  onSettings,
  onBack,
  back,
}: {
  name: string;
  accent: string;
  onSettings?: () => void;
  onBack: () => void;
  back: string;
}) {
  return (
    <header className="deck-band pk-band pk-mate-band" data-accent={accent || undefined}>
      <Bot size={16} aria-hidden="true" />
      <h1 className="pk-band__title">{name}</h1>
      {onSettings === undefined ? null : (
        <IconButton label="Its settings" onClick={onSettings}>
          <SlidersHorizontal size={16} aria-hidden="true" />
        </IconButton>
      )}
      <Back label={back} onClick={onBack} />
    </header>
  );
}

/** Finds the Mac the first mate is on. */
export function MateView({ origin, id }: { origin: string; id: string }) {
  const fleet = useFleet();
  useEffect(() => {
    void start();
  }, []);
  const mac = fleet.macs.find((one) => one.machine.origin === origin) ?? macOf(origin);
  if (mac === undefined)
    return (
      <section className="pk-screen" aria-label="First mate">
        <Band title="" onBack={backToList} back="Home" />
        <div className="pk-body">
          <Trouble says={fleet.loaded ? "This phone is not paired with that Mac." : ""} />
        </div>
      </section>
    );
  return <Mate mac={mac} id={id} />;
}

/** The chosen answer row of an item, kept with its words while he leaves and comes back. */
type Chosen = {
  item: string;
  at: number;
  words: string;
};

function Mate({ mac, id }: { mac: Mac; id: string }) {
  const machine = mac.machine;
  const fleet = useFleet();
  const [read, reread] = useJob(machine, id);
  const listed = mac.live.find((one) => one.id === id);
  const project = listed?.project_id ?? read.thread?.session.hosted?.project;
  const [contract] = useRead<FirstMateContract>(
    machine,
    project === undefined ? undefined : mateRoute(project),
  );
  const [errands] = useRead<Errands>(
    machine,
    project === undefined ? undefined : mateRoute(project, "/errands"),
  );
  const [reminders] = useRead<FirstMateReminders>(
    machine,
    project === undefined ? undefined : mateRoute(project, "/reminders"),
  );
  const [tab, setTab] = useState<"talk" | "record">("talk");
  /** The area chosen, by name: an area that empties gives way to the first. */
  const [area, setArea] = useState<string | undefined>(undefined);
  const [backAt, setBackAt] = useState<number | undefined>(undefined);
  const [says, setSays] = useState("");
  const name = mateName(contract.value, listed?.title ?? read.thread?.session.title);
  const accent = accentOf(contract.value);
  const band = (
    <MateBand
      name={name}
      accent={accent}
      onSettings={() => go(mateSettingsPath(machine.origin, id))}
      onBack={backToList}
      back="Home"
    />
  );
  if (read.thread === undefined)
    return (
      <section className="pk-screen" aria-label={name}>
        {band}
        <div className="pk-body">
          <Trouble says={read.error ?? ""} />
        </div>
      </section>
    );
  const session = read.thread.session;
  const waiting = session.waiting_for ?? [];
  const areas = areasOf(waiting);
  const chosenArea = area !== undefined && areas.includes(area) ? area : areas[0];
  const items = broughtOf(waiting, chosenArea);
  const item = items[0];
  const said = saidOf(read.thread.rows);
  const aside =
    session.hosted?.talk === "" && (backAt === undefined || plainReplies(said) > backAt);
  const { about, plain } = sorted(said, item?.id, aside);
  const alone = aside || item === undefined;
  const talk = (alone ? plain : about).slice(-6);
  const run = async (act: () => Promise<void>) => {
    setSays("");
    const refused = await attempt(act, machine);
    if (refused !== null) setSays(refused);
    reread();
    void loadLists(machine.origin);
    return refused === null;
  };
  const post = (path: string, body: unknown) => async () => {
    await call(machine, path, {
      method: "POST",
      body,
    });
  };
  const titled = (job: string) => {
    // The first mate's own Mac first: two Macs may hold a Job by the same id.
    for (const one of [
      mac,
      ...fleet.macs.filter((other) => other.machine.origin !== machine.origin),
    ]) {
      const found = one.live.find((session) => session.id === job);
      if (found !== undefined) return itemOf(one, found);
    }
    return undefined;
  };
  const switches = contract.value?.switches ?? [];
  const open = (errands.value?.errands ?? []).filter((one) => one.state === "open");
  const asked = (reminders.value?.reminders ?? []).filter((one) => one.for_him === true);
  return (
    <section className="pk-screen pk-mate" aria-label={name} data-accent={accent || undefined}>
      {band}
      <div className="pk-mate-head">
        <nav className="pk-places pk-mate-tabs" aria-label="Talk or Record">
          {(
            [
              [
                "talk",
                "Talk",
                MessagesSquare,
              ],
              [
                "record",
                "Record",
                History,
              ],
            ] as const
          ).map(([which, label, Glyph]) => (
            <button
              key={which}
              type="button"
              className="pk-places__place"
              aria-current={tab === which ? "page" : undefined}
              data-here={tab === which || undefined}
              onClick={() => setTab(which)}
            >
              <Glyph size={14} aria-hidden="true" />
              {label}
            </button>
          ))}
        </nav>
        {areas.length === 0 || tab !== "talk" ? null : (
          <div className="pk-mate-areas" role="group" aria-label="Areas">
            {areas.map((one) => (
              <button
                key={one}
                type="button"
                className="pk-mate-area"
                aria-pressed={chosenArea === one}
                onClick={() => setArea(one)}
              >
                {one}
              </button>
            ))}
          </div>
        )}
      </div>
      {tab === "record" ? (
        <div className="pk-body pk-mate-body">
          {project === undefined ? null : (
            <MateRecord machine={machine} project={project} titled={titled} />
          )}
        </div>
      ) : (
        <>
          <div className="pk-body pk-mate-body">
            {item === undefined ? null : aside ? (
              <button
                type="button"
                className="pk-mate-waits"
                onClick={() => setBackAt(plainReplies(said))}
              >
                <CornerUpLeft size={14} aria-hidden="true" />
                <span className="pk-mate-waits__word">Waits</span>
                <span className="pk-mate-waits__question">{item.text}</span>
              </button>
            ) : (
              <Brought
                key={item.id}
                machine={machine}
                session={id}
                item={item}
                titled={titled}
                onSend={(body) => run(post("/api/sessions/waiting/answer", body))}
                onLater={() =>
                  void run(
                    post(LATER_ROUTE, {
                      session_id: id,
                      id: item.id,
                    }),
                  )
                }
              />
            )}
            {aside || items[1] === undefined ? null : (
              <p className="pk-mate-next">
                <span>Next</span>
                <span className="pk-mate-next__question">{items[1].text}</span>
              </p>
            )}
            <Trouble says={says} />
            <Bubbles talk={talk} ruled={!alone} />
            {open.length === 0 && asked.length === 0 ? null : (
              <section className="pk-mate-side" aria-label="Errands">
                <h2 className="pk-mate-side__head">Errands</h2>
                {open.map((one) => (
                  <p key={one.id} className="pk-mate-side__line">
                    {one.words}
                  </p>
                ))}
                {asked.map((one) => (
                  <p key={one.id} className="pk-mate-side__line pk-mate-side__line--when">
                    <span className="pk-mate-side__when">{remindedAt(one)}</span>
                    <span>{one.words}</span>
                  </p>
                ))}
              </section>
            )}
            {switches.length === 0 ? null : (
              <section className="pk-mate-side" aria-label="Does on its own">
                <h2 className="pk-mate-side__head">Does on its own</h2>
                {switches.map((one) => (
                  <p key={one.name} className="pk-mate-side__line pk-mate-side__line--switch">
                    <span>{SWITCH_NAMES[one.name]}</span>
                    <span className="pk-mate-side__mode" data-mode={one.mode}>
                      {MODE_WORDS[one.mode]}
                    </span>
                  </p>
                ))}
              </section>
            )}
          </div>
          <div className="pk-dock">
            <SessionComposer
              bare
              compact
              slim
              sketchless
              enterBreaks
              label="Tell the first mate"
              working={session.hosted?.turn.state === "working"}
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
              draftKey={talkKey(id)}
              onSend={(sent) => {
                // Fleet tells the first mate which item was on screen, and it sorts the words itself (`join_talk`).
                const body: SendSessionMessageBody = {
                  session_id: id,
                  text: sent.text.trim(),
                  ...(aside || item === undefined
                    ? {}
                    : {
                        on_screen: item.id,
                      }),
                };
                return run(post("/api/sessions/message", body));
              }}
            />
          </div>
        </>
      )}
    </section>
  );
}

/** Talk as bubbles, his on the right: under a rule where it follows the item, alone where it stands in its place. */
export function Bubbles({ talk, ruled }: { talk: Talk; ruled: boolean }) {
  if (talk.length === 0) return null;
  return (
    <ol className="pk-mate-talk" data-ruled={ruled || undefined} aria-label="Talk">
      {talk.map((one, at) => (
        <li key={at} className="pk-mate-bubble" data-mine={one.mine || undefined}>
          {one.words}
        </li>
      ))}
    </ol>
  );
}

/**
 * One item it brought, native's `render_item`: the question in large type, the Jobs it is about a line each with their state,
 * its read as one muted line, then the answers as rows, nothing chosen at first. The first is its pick, with the pixel first
 * mate pointing at it. A chosen row is a field holding its words; his own answer is the last row. Send stays grey until a
 * row is chosen; Later is quiet text.
 */
function Brought({
  machine,
  session,
  item,
  titled,
  onSend,
  onLater,
}: {
  machine: Machine;
  session: string;
  item: WaitingItem;
  titled: (job: string) => ReturnType<typeof itemOf> | undefined;
  onSend: (body: unknown) => Promise<boolean>;
  onLater: () => void;
}) {
  const options = item.options ?? [];
  const [kept, setKept, clear] = useKept<Chosen | undefined>(
    `first-mate:answer:${machine.origin}:${session}`,
    undefined,
  );
  const chosen = kept?.item === item.id ? kept : undefined;
  const [sending, setSending] = useState(false);
  const field = useRef<HTMLTextAreaElement>(null);
  const own = options.length;
  useEffect(() => {
    const box = field.current;
    if (box === null) return;
    box.style.height = "auto";
    box.style.height = `${box.scrollHeight}px`;
  }, [
    chosen?.at,
    chosen?.words,
  ]);
  const choose = (at: number) => {
    setKept({
      item: item.id,
      at,
      words: options[at]?.label ?? "",
    });
    requestAnimationFrame(() => {
      const box = field.current;
      if (box === null) return;
      box.focus();
      box.setSelectionRange(box.value.length, box.value.length);
    });
  };
  const words = chosen?.words.trim() ?? "";
  const ready = chosen !== undefined && !(chosen.at === own && words === "");
  const send = async () => {
    if (!ready || sending || chosen === undefined) return;
    const choice = options[chosen.at]?.label === words ? chosen.at : undefined;
    if (choice === undefined && words === "") return;
    setSending(true);
    const went = await onSend({
      session_id: session,
      item_id: item.id,
      ...(choice === undefined
        ? {
            text: words,
          }
        : {
            choice,
          }),
    });
    setSending(false);
    if (went) clear();
  };
  const about = aboutOf(item);
  const read = readOf(item);
  return (
    <article className="pk-mate-item" aria-label={item.text}>
      <h2 className="pk-mate-item__question">{item.text}</h2>
      {about.length === 0 ? null : (
        <ul className="pk-mate-item__jobs" aria-label="The Jobs it is about">
          {about.map((job) => {
            const one = titled(job);
            return (
              <li key={job}>
                <button
                  type="button"
                  className="pk-mate-item__job"
                  onClick={() => one !== undefined && go(jobPath(one.mac.machine.origin, job))}
                >
                  {one === undefined ? null : (
                    <StateGlyph state={one.state} said={one.said} size={14} />
                  )}
                  <span className="pk-mate-item__title">{one?.session.title ?? job}</span>
                  <span className="pk-mate-item__said">{one?.said}</span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
      {read === undefined ? null : <p className="pk-mate-item__read">{read}</p>}
      <div className="pk-mate-answers" role="radiogroup" aria-label="Answers">
        {[
          ...options.map((one) => one.label),
          "Your own answer",
        ].map((label, at) => {
          const on = chosen?.at === at;
          const pick = at === 0 && at < own;
          return (
            <div
              key={at}
              className="pk-mate-answer"
              data-on={on || undefined}
              data-own={at === own || undefined}
            >
              {!pick ? null : (
                <span className="pk-mate-answer__pick">
                  <Tooltip label="My pick">
                    <span className="pk-mate-answer__sprite" role="img" aria-label="My pick">
                      <MateSprite />
                    </span>
                  </Tooltip>
                </span>
              )}
              {on ? (
                <>
                  <span className="pk-mate-answer__radio" data-on aria-hidden="true" />
                  <textarea
                    ref={field}
                    className="pk-mate-answer__field"
                    rows={1}
                    aria-label="Your answer"
                    value={chosen.words}
                    onChange={(event) =>
                      setKept({
                        ...chosen,
                        words: event.currentTarget.value,
                      })
                    }
                  />
                </>
              ) : (
                <button
                  type="button"
                  className="pk-mate-answer__press"
                  role="radio"
                  aria-checked={false}
                  aria-label={pick ? `${label}, my pick` : label}
                  onClick={() => choose(at)}
                >
                  <span className="pk-mate-answer__radio" aria-hidden="true" />
                  <span className="pk-mate-answer__words">{label}</span>
                </button>
              )}
            </div>
          );
        })}
      </div>
      <div className="pk-mate-item__acts">
        <span className="pk-mate-send" data-ready={ready || undefined}>
          <Tooltip label="Send the chosen answer">
            <Button
              variant="secondary"
              disabled={!ready}
              pending={sending}
              onClick={() => void send()}
            >
              Send
            </Button>
          </Tooltip>
        </span>
        <Tooltip label="Bring this after the rest">
          <button type="button" className="pk-mate-later" onClick={onLater}>
            Later
          </button>
        </Tooltip>
      </div>
    </article>
  );
}
