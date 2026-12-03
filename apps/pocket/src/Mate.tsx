// A project's first mate on the phone, native's `MateView` sized for it: Talk and Record at the top with the area chips under
// them. Talk is the first mate's Job thread, the one any Job opens to, with its errands, reminders and what it does on its own
// folded to one line over it; its asks with choices are one brought item at a time, the area chosen first.
// `.armada/documents/first-mate-bridge.html`, 2 and 3 Dec 2026.

import { useEffect, useRef, useState } from "react";
import {
  Bot,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  History,
  ListTodo,
  MessagesSquare,
  SlidersHorizontal,
} from "lucide-react";
import { Button } from "./kit/components/primitives/Button/Button";
import { Card } from "./kit/components/primitives/Card/Card";
import { Tooltip } from "./kit/components/primitives/Tooltip/Tooltip";
import { useKept } from "./kit/components/keep";
import type {
  Errands,
  FirstMateContract,
  FirstMateReminder,
  FirstMateReminders,
  FirstMateSwitchMode,
  FirstMateSwitchName,
  WaitingItem,
} from "./wire";

import {
  aboutOf,
  accentOf,
  areasOf,
  broughtOf,
  mateName,
  mateRoute,
  readOf,
  useRead,
} from "./firstMate";
import { itemOf, macOf, start, useFleet, type Mac } from "./fleet";
import { Thread, type AskActs } from "./Job";
import { useJob } from "./jobState";
import { StateGlyph } from "./JobList";
import type { Machine } from "./machines";
import { MateRecord } from "./MateRecord";
import { MateSprite } from "./MateSprite";
import { backToList, go, jobPath, mateSettingsPath } from "./router";
import { Back, Band, IconButton, Trouble } from "./ui";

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
  const [read] = useJob(machine, id);
  const listed = mac.live.find((one) => one.id === id);
  const project = listed?.project_id ?? read.thread?.session.hosted?.project;
  const [contract] = useRead<FirstMateContract>(
    machine,
    project === undefined ? undefined : mateRoute(project),
  );
  const [tab, setTab] = useState<"talk" | "record">("talk");
  /** The area chosen, by name: an area that empties gives way to the first. */
  const [area, setArea] = useState<string | undefined>(undefined);
  /** The item on the card, by id: the chosen area's first until he steps. */
  const [shown, setShown] = useState<string | undefined>(undefined);
  const name = mateName(contract.value, listed?.title ?? read.thread?.session.title);
  const accent = accentOf(contract.value);
  const areas = areasOf(read.thread?.session.waiting_for ?? []);
  const chosenArea = area !== undefined && areas.includes(area) ? area : areas[0];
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
  return (
    <section className="pk-screen pk-mate" aria-label={name} data-accent={accent || undefined}>
      <MateBand
        name={name}
        accent={accent}
        onSettings={() => go(mateSettingsPath(machine.origin, id))}
        onBack={backToList}
        back="Home"
      />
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
                onClick={() => {
                  setArea(one);
                  setShown(undefined);
                }}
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
        <Thread
          machine={machine}
          id={id}
          several={fleet.macs.length > 1}
          inside={{
            label: "Tell the first mate",
            ...(project === undefined
              ? {}
              : {
                  above: (
                    <Side machine={machine} project={project} switches={contract.value?.switches} />
                  ),
                }),
            card: (items, acts) => {
              const order = broughtOf(items, chosenArea);
              const at = Math.max(
                0,
                order.findIndex((one) => one.id === shown),
              );
              const item = order[at];
              if (item === undefined)
                return {
                  card: null,
                };
              const back = order[at - 1];
              const on = order[at + 1];
              return {
                card: (
                  <Brought
                    key={item.id}
                    machine={machine}
                    session={id}
                    item={item}
                    titled={titled}
                    acts={acts}
                    {...(back === undefined
                      ? {}
                      : {
                          onBack: () => setShown(back.id),
                        })}
                    {...(on === undefined
                      ? {}
                      : {
                          onNext: () => setShown(on.id),
                        })}
                  />
                ),
                onScreen: item.id,
              };
            },
          }}
        />
      )}
    </section>
  );
}

/**
 * Its errands, the reminders he asked for, and what it does on its own, folded to one line over the thread. Open, each is
 * plain text: native's `render_rail`.
 */
function Side({
  machine,
  project,
  switches,
}: {
  machine: Machine;
  project: string;
  switches: FirstMateContract["switches"] | undefined;
}) {
  const [errands] = useRead<Errands>(machine, mateRoute(project, "/errands"));
  const [reminders] = useRead<FirstMateReminders>(machine, mateRoute(project, "/reminders"));
  const [open, setOpen] = useState(false);
  const running = (errands.value?.errands ?? []).filter((one) => one.state === "open");
  const asked = (reminders.value?.reminders ?? []).filter((one) => one.for_him === true);
  const own = switches ?? [];
  const errandsShown = running.length > 0 || asked.length > 0;
  if (!errandsShown && own.length === 0) return null;
  const said = [
    ...(errandsShown
      ? [
          "Errands",
        ]
      : []),
    ...(own.length === 0
      ? []
      : [
          "Does on its own",
        ]),
  ].join(" · ");
  return (
    <div className="pk-mate-fold" data-open={open || undefined}>
      <button
        type="button"
        className="pk-mate-fold__line"
        aria-expanded={open}
        onClick={() => setOpen((was) => !was)}
      >
        <ListTodo size={14} aria-hidden="true" />
        <span className="pk-mate-fold__said">{said}</span>
        <ChevronDown size={14} aria-hidden="true" className="pk-mate-fold__chevron" />
      </button>
      {!open ? null : (
        <div className="pk-mate-fold__body">
          {!errandsShown ? null : (
            <section className="pk-mate-side" aria-label="Errands">
              <h2 className="pk-mate-side__head">Errands</h2>
              {running.map((one) => (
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
          {own.length === 0 ? null : (
            <section className="pk-mate-side" aria-label="Does on its own">
              <h2 className="pk-mate-side__head">Does on its own</h2>
              {own.map((one) => (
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
      )}
    </div>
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
  acts,
  onBack,
  onNext,
}: {
  machine: Machine;
  session: string;
  item: WaitingItem;
  titled: (job: string) => ReturnType<typeof itemOf> | undefined;
  acts: AskActs;
  onBack?: () => void;
  onNext?: () => void;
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
    const went = await acts.answer({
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
    <Card className="pk-mate-item" role="article" aria-label={item.text}>
      {onBack === undefined && onNext === undefined ? null : (
        <div className="pk-mate-item__steps">
          {(
            [
              [
                "The ask before",
                ChevronLeft,
                onBack,
              ],
              [
                "The ask after",
                ChevronRight,
                onNext,
              ],
            ] as const
          ).map(([label, Glyph, step]) => (
            <Tooltip key={label} label={label} asChild>
              <Button
                variant="ghost"
                size="sm"
                iconOnly
                aria-label={label}
                disabled={step === undefined}
                onClick={() => step?.()}
              >
                <Glyph size={16} aria-hidden="true" />
              </Button>
            </Tooltip>
          ))}
        </div>
      )}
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
          <button type="button" className="pk-mate-later" onClick={() => void acts.later(item.id)}>
            Later
          </button>
        </Tooltip>
      </div>
    </Card>
  );
}
