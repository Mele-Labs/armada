// A project's first mate's settings on the phone, native's `settings/first_mate.rs`: whether it runs, its name and colour; what
// it brings you before approving, with its two examples under each line, and the files it flags; Off, Try or On for each thing
// it may do unasked; its limits; the rules you taught it; and the whole of it as text. Each change saves the contract whole
// (`save_first_mate`), and the page draws what Fleet answers. Approved 2 and 3 Dec 2026.

import { useEffect, useState, type ReactNode } from "react";
import { Check, FileText, Gauge, X } from "lucide-react";
import { Button } from "./kit/components/primitives/Button/Button";
import { Input } from "./kit/components/primitives/Input/Input";
import { Slider } from "./kit/components/primitives/Slider/Slider";
import { Switch } from "./kit/components/primitives/Switch/Switch";
import { Textarea } from "./kit/components/primitives/Textarea/Textarea";
import { Tooltip } from "./kit/components/primitives/Tooltip/Tooltip";
import { forgetKept, readKept, useKept } from "./kit/components/keep";
import type {
  BringsExamples,
  FirstMateContract,
  FirstMateSwitchMode,
  FirstMateSwitchName,
} from "./wire";

import { call, refusal } from "./client";
import { accentOf, COLOURS, mateName, mateRoute, useRead } from "./firstMate";
import { loadLists, macOf, start, useFleet, type Mac } from "./fleet";
import { MateBand } from "./Mate";
import { backToList, go, matePath } from "./router";
import { Band, IconButton, Trouble } from "./ui";

/** The kinds of change Fleet names in `brings`; any other line is his own words. */
const KINDS = [
  [
    "ui",
    "UI changes",
  ],
  [
    "database",
    "Database changes",
  ],
  [
    "api_contracts",
    "API contract changes",
  ],
  [
    "wire",
    "Wire changes",
  ],
] as const;
const isKind = (line: string) => KINDS.some(([kind]) => kind === line);

/** The things it may do unasked, in the page's order, with what each covers. */
const SWITCHES: [
  FirstMateSwitchName,
  string,
  string,
][] = [
  [
    "answer_simple_asks",
    "Answer simple asks",
    "Questions a Job could settle from the docs",
  ],
  [
    "nudge_stuck_jobs",
    "Nudge stuck Jobs",
    "Jobs looping or idle for 20 minutes",
  ],
  [
    "fold_duplicate_work",
    "Fold duplicate work",
    "Two Jobs doing the same thing",
  ],
];
const MODES: [
  FirstMateSwitchMode,
  string,
][] = [
  [
    "off",
    "Off",
  ],
  [
    "trial",
    "Try",
  ],
  [
    "acting",
    "On",
  ],
];

/** The slider's stops for Jobs building at once, the last no cap. */
const CAPS = [
  "1",
  "2",
  "3",
  "4",
  "5",
  "6",
  "7",
  "8",
  "No cap",
];
const capOf = (cap: number | undefined) =>
  cap === undefined ? "No cap" : String(Math.min(8, Math.max(1, cap)));

/** The time a night pause starts where none was set. */
const NIGHT_AT = "19:00";
const nightAt = (typed: string): string | undefined => {
  const found = /^(\d{1,2}):(\d{2})$/.exec(typed.trim());
  if (found === null) return undefined;
  const [hours, minutes] = [
    Number(found[1]),
    Number(found[2]),
  ];
  return hours < 24 && minutes < 60
    ? `${String(hours).padStart(2, "0")}:${String(minutes).padStart(2, "0")}`
    : undefined;
};
const tokensSaid = (tokens: number | undefined) =>
  tokens === undefined ? "" : tokens.toLocaleString("en-US");

export function MateSettings({ origin, id }: { origin: string; id: string }) {
  const fleet = useFleet();
  useEffect(() => {
    void start();
  }, []);
  const mac = fleet.macs.find((one) => one.machine.origin === origin) ?? macOf(origin);
  if (mac === undefined)
    return (
      <section className="pk-screen" aria-label="First mate settings">
        <Band title="" onBack={backToList} back="Home" />
        <div className="pk-body">
          <Trouble says={fleet.loaded ? "This phone is not paired with that Mac." : ""} />
        </div>
      </section>
    );
  return <Settings mac={mac} id={id} />;
}

/** A card of settings rows. */
const SetCard = ({ label, children }: { label: string; children: ReactNode }) => (
  <section className="pk-set-card" aria-label={label}>
    {children}
  </section>
);

/** One row: its title and what it does on the left, its control in the fixed column on the right, and anything under it. */
function SetRow({
  title,
  says,
  control,
  children,
}: {
  title: string;
  says?: string;
  control?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <div className="pk-set-row">
      <div className="pk-set-row__head">
        <span className="pk-set-row__text">
          <span className="pk-set-row__title">{title}</span>
          {says === undefined ? null : <span className="pk-set-row__says">{says}</span>}
        </span>
        {control === undefined ? null : <span className="pk-set-row__control">{control}</span>}
      </div>
      {children === undefined ? null : <div className="pk-set-row__under">{children}</div>}
    </div>
  );
}

/** One line of a list, its words and the press that removes it. */
const SetLine = ({ line, onRemove }: { line: string; onRemove: () => void }) => (
  <div className="pk-set-line">
    <span className="pk-set-line__words">{line}</span>
    <IconButton label="Remove" onClick={onRemove}>
      <X size={14} aria-hidden="true" />
    </IconButton>
  </div>
);

/** A field and its Add, kept while he types. */
function AddLine({
  keep,
  placeholder,
  onAdd,
}: {
  keep: string;
  placeholder: string;
  onAdd: (line: string) => void;
}) {
  const [words, setWords] = useKept(keep, "");
  const add = () => {
    if (words.trim() === "") return;
    onAdd(words.trim());
    forgetKept(keep);
  };
  return (
    <div className="pk-set-add">
      <Input
        aria-label={placeholder}
        placeholder={placeholder}
        value={words}
        onChange={(event) => setWords(event.currentTarget.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter") add();
        }}
      />
      <Button variant="secondary" size="sm" disabled={words.trim() === ""} onClick={add}>
        Add
      </Button>
    </div>
  );
}

/** Off, Try and On, or Keep running and Pause at: the segment set is the one chosen. */
function Segments<T extends string>({
  label,
  value,
  choices,
  onPick,
}: {
  label: string;
  value: T;
  choices: readonly (readonly [
    T,
    string,
  ])[];
  onPick: (value: T) => void;
}) {
  return (
    <span className="pk-places pk-seg" role="radiogroup" aria-label={label}>
      {choices.map(([one, word]) => (
        <button
          key={one}
          type="button"
          role="radio"
          aria-checked={value === one}
          className="pk-places__place"
          data-here={value === one || undefined}
          onClick={() => value !== one && onPick(one)}
        >
          {word}
        </button>
      ))}
    </span>
  );
}

function Settings({ mac, id }: { mac: Mac; id: string }) {
  const machine = mac.machine;
  const listed = mac.live.find((one) => one.id === id);
  const project = listed?.project_id;
  const [read, , set] = useRead<FirstMateContract>(
    machine,
    project === undefined ? undefined : mateRoute(project),
  );
  const [examples] = useRead<BringsExamples>(
    machine,
    project === undefined ? undefined : mateRoute(project, "/brings_examples"),
  );
  const [says, setSays] = useState("");
  const [saving, setSaving] = useState(false);
  const [text, setText] = useState(false);
  const contract = read.value;
  const [name, setName] = useState<string | undefined>(undefined);
  const [tokens, setTokens] = useState<string | undefined>(undefined);
  const [night, setNight] = useState<string | undefined>(undefined);
  const wordsKey = `first-mate:words:${machine.origin}:${project ?? ""}`;
  const [words, setWords] = useState("");
  const shown = mateName(contract, listed?.title);
  const accent = accentOf(contract);
  const band = (
    <MateBand
      name={shown}
      accent={accent}
      onBack={() => go(matePath(machine.origin, id))}
      back="Back to the first mate"
    />
  );
  if (contract === undefined || project === undefined)
    return (
      <section className="pk-screen" aria-label="First mate settings">
        {band}
        <div className="pk-body">
          <Trouble
            says={
              read.error ??
              (listed !== undefined && project === undefined
                ? "This first mate is in no project."
                : "")
            }
          />
        </div>
      </section>
    );
  /** The contract saved whole with one change, and what Fleet answers drawn. */
  const save = async (change: (was: FirstMateContract) => FirstMateContract) => {
    setSays("");
    setSaving(true);
    try {
      const answered = await call(machine, mateRoute(project), {
        method: "POST",
        body: change(contract),
      });
      set((await answered.json()) as FirstMateContract);
      void loadLists(machine.origin);
      return true;
    } catch (why) {
      setSays(refusal(why, machine));
      return false;
    } finally {
      setSaving(false);
    }
  };
  const brings = contract.brings ?? [];
  const own = brings.filter((line) => !isKind(line));
  const modeOf = (switch_: FirstMateSwitchName): FirstMateSwitchMode =>
    contract.switches?.find((one) => one.name === switch_)?.mode ?? "off";
  const pauses = contract.nights !== undefined && contract.nights !== "keep_running";
  const pauseAt =
    contract.nights !== undefined && contract.nights !== "keep_running"
      ? contract.nights.pause_at.at
      : NIGHT_AT;
  const examplesOf = (line: string, named?: string) => {
    const one = examples.value?.examples.find((example) => example.line === line);
    if (one === undefined) return null;
    return (
      <div className="pk-set-examples" aria-label={`Examples under ${named ?? line}`}>
        <p className="pk-set-example">
          <Tooltip label="Would bring">
            <span className="pk-glyph" data-bucket="done" role="img" aria-label="Would bring">
              <Check size={12} aria-hidden="true" />
            </span>
          </Tooltip>
          <span>{one.would_bring}</span>
        </p>
        <p className="pk-set-example">
          <Tooltip label="Would not">
            <span className="pk-glyph" role="img" aria-label="Would not">
              <X size={12} aria-hidden="true" />
            </span>
          </Tooltip>
          <span>{one.would_not}</span>
        </p>
      </div>
    );
  };
  const reached =
    contract.past_cap_since === undefined
      ? undefined
      : new Date(contract.past_cap_since).toLocaleTimeString([], {
          hour: "2-digit",
          minute: "2-digit",
          hour12: false,
        });
  return (
    <section className="pk-screen" aria-label="First mate settings">
      {band}
      <div className="pk-body pk-set">
        <p className="pk-set__purpose">{`What ${listed?.project ?? project}'s first mate brings you, and what it does on its own.`}</p>
        <SetCard label="Who">
          <SetRow
            title="Runs"
            says="Off ends its session; its row stays, grey."
            control={
              <Switch
                size="sm"
                checked={contract.on === true}
                disabled={saving}
                onChange={() =>
                  void save((was) => ({
                    ...was,
                    on: was.on !== true,
                  }))
                }
              >
                <span className="pk-sr">Runs</span>
              </Switch>
            }
          />
          <SetRow title="Name" says="What its row and its items are called.">
            <Input
              aria-label="Name"
              placeholder="First mate"
              value={name ?? contract.name ?? ""}
              onChange={(event) => setName(event.currentTarget.value)}
              onBlur={() => {
                if (name === undefined || name.trim() === (contract.name ?? "")) return;
                void save((was) => ({
                  ...was,
                  name: name.trim(),
                })).then(() => setName(undefined));
              }}
              onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
            />
          </SetRow>
          <SetRow
            title="Colour"
            control={
              <span className="pk-set-colours" role="radiogroup" aria-label="Colour">
                {COLOURS.map((one) => (
                  <Tooltip key={one.said} label={one.said}>
                    <button
                      type="button"
                      role="radio"
                      aria-checked={accent === one.accent}
                      aria-label={one.said}
                      className="pk-set-colour"
                      data-colour={one.accent || undefined}
                      onClick={() =>
                        accent !== one.accent &&
                        void save((was) => ({
                          ...was,
                          accent: one.accent,
                        }))
                      }
                    />
                  </Tooltip>
                ))}
              </span>
            }
          />
        </SetCard>
        <SetCard label="Brings you before approving">
          <SetRow
            title="Brings you before approving"
            says="It asks you about these and settles the rest."
          />
          {KINDS.map(([kind, said]) => {
            const on = brings.includes(kind);
            return (
              <SetRow
                key={kind}
                title={said}
                control={
                  <Switch
                    size="sm"
                    checked={on}
                    disabled={saving}
                    onChange={() =>
                      void save((was) => ({
                        ...was,
                        brings: on
                          ? (was.brings ?? []).filter((line) => line !== kind)
                          : [
                              kind,
                              ...(was.brings ?? []),
                            ],
                      }))
                    }
                  >
                    <span className="pk-sr">{said}</span>
                  </Switch>
                }
              >
                {on ? examplesOf(kind, said) : undefined}
              </SetRow>
            );
          })}
          <SetRow title="In your words">
            {own.map((line) => (
              <div key={line} className="pk-set-lined">
                <SetLine
                  line={line}
                  onRemove={() =>
                    void save((was) => ({
                      ...was,
                      brings: (was.brings ?? []).filter((one) => one !== line),
                    }))
                  }
                />
                {examplesOf(line)}
              </div>
            ))}
            <AddLine
              keep={`first-mate:add-brings:${project}`}
              placeholder="Add what it brings you, in your words"
              onAdd={(line) =>
                void save((was) => ({
                  ...was,
                  brings: [
                    ...(was.brings ?? []),
                    line,
                  ],
                }))
              }
            />
          </SetRow>
          <SetRow title="Files it flags" says="A Job that changes any of these is brought to you.">
            {(contract.pinned_paths ?? []).map((path) => (
              <SetLine
                key={path}
                line={path}
                onRemove={() =>
                  void save((was) => ({
                    ...was,
                    pinned_paths: (was.pinned_paths ?? []).filter((one) => one !== path),
                  }))
                }
              />
            ))}
            <AddLine
              keep={`first-mate:add-path:${project}`}
              placeholder="Add a file or folder, such as crates/ipc/**"
              onAdd={(path) =>
                void save((was) => ({
                  ...was,
                  pinned_paths: [
                    ...(was.pinned_paths ?? []),
                    path,
                  ],
                }))
              }
            />
          </SetRow>
        </SetCard>
        <SetCard label="Does on its own">
          <SetRow
            title="Does on its own"
            says="Try: it tells you what it would have done, and does nothing."
          />
          {SWITCHES.map(([switch_, title, covers]) => (
            <SetRow
              key={switch_}
              title={title}
              says={covers}
              control={
                <Segments
                  label={title}
                  value={modeOf(switch_)}
                  choices={MODES}
                  onPick={(mode) =>
                    void save((was) => ({
                      ...was,
                      switches: SWITCHES.map(([name]) => ({
                        name,
                        mode:
                          name === switch_
                            ? mode
                            : (was.switches?.find((one) => one.name === name)?.mode ?? "off"),
                      })),
                    }))
                  }
                />
              }
            />
          ))}
        </SetCard>
        <SetCard label="Limits">
          <SetRow
            title="Jobs building at once"
            says="Past this, it holds a Job's start and starts it once one lands."
          >
            <Slider
              aria-label="Jobs building at once"
              steps={CAPS}
              value={capOf(contract.building_cap)}
              onChange={(step) => {
                const cap = step === "No cap" ? undefined : Number(step);
                if (cap === contract.building_cap) return;
                void save((was) => {
                  const { building_cap: _, ...rest } = was;
                  return cap === undefined
                    ? rest
                    : {
                        ...rest,
                        building_cap: cap,
                      };
                });
              }}
            />
          </SetRow>
          <SetRow
            title="Daily tokens"
            says="Past this, it stops acting until midnight and Jobs ask you directly."
          >
            <div className="pk-set-tokens">
              <Input
                aria-label="Daily tokens"
                inputMode="numeric"
                placeholder="No cap"
                unit="tokens"
                value={tokens ?? tokensSaid(contract.daily_tokens)}
                onChange={(event) => setTokens(event.currentTarget.value)}
                onBlur={() => {
                  if (tokens === undefined) return;
                  const digits = tokens.replace(/[,\s_]/g, "");
                  if (digits !== "" && !/^\d+$/.test(digits)) {
                    setSays("Daily tokens is a whole number, or blank for no cap.");
                    return;
                  }
                  const cap = digits === "" ? undefined : Number(digits);
                  setTokens(undefined);
                  if (cap === contract.daily_tokens) return;
                  void save((was) => {
                    const { daily_tokens: _, ...rest } = was;
                    return cap === undefined
                      ? rest
                      : {
                          ...rest,
                          daily_tokens: cap,
                        };
                  });
                }}
                onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
              />
              {reached === undefined ? null : (
                <Tooltip
                  label={`Reached at ${reached}. It stops acting until midnight, and Jobs ask you directly.`}
                >
                  <span className="pk-set-reached" role="status" aria-label="Daily tokens reached">
                    <Gauge size={12} aria-hidden="true" />
                    Reached
                  </span>
                </Tooltip>
              )}
            </div>
          </SetRow>
          <SetRow title="At night" says="Paused Jobs resume in the morning when you are back.">
            <div className="pk-set-night">
              <Segments
                label="At night"
                value={pauses ? "pause" : "keep"}
                choices={[
                  [
                    "keep",
                    "Keep running",
                  ],
                  [
                    "pause",
                    "Pause at",
                  ],
                ]}
                onPick={(one) =>
                  void save((was) => ({
                    ...was,
                    nights:
                      one === "keep"
                        ? "keep_running"
                        : {
                            pause_at: {
                              at: NIGHT_AT,
                            },
                          },
                  }))
                }
              />
              {!pauses ? null : (
                <Input
                  aria-label="Pause at"
                  value={night ?? pauseAt}
                  onChange={(event) => setNight(event.currentTarget.value)}
                  onBlur={() => {
                    if (night === undefined) return;
                    const at = nightAt(night);
                    setNight(undefined);
                    if (at === undefined) {
                      setSays("A time is written as 21:30.");
                      return;
                    }
                    if (at !== pauseAt)
                      void save((was) => ({
                        ...was,
                        nights: {
                          pause_at: {
                            at,
                          },
                        },
                      }));
                  }}
                  onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
                />
              )}
            </div>
          </SetRow>
        </SetCard>
        <SetCard label="Rules you taught it">
          <SetRow title="Rules you taught it" says="It keeps to these over anything else.">
            {(contract.rules ?? []).map((rule) => (
              <SetLine
                key={rule}
                line={rule}
                onRemove={() =>
                  void save((was) => ({
                    ...was,
                    rules: (was.rules ?? []).filter((one) => one !== rule),
                  }))
                }
              />
            ))}
            <AddLine
              keep={`first-mate:add-rule:${project}`}
              placeholder="Add a rule"
              onAdd={(rule) =>
                void save((was) => ({
                  ...was,
                  rules: [
                    ...(was.rules ?? []),
                    rule,
                  ],
                }))
              }
            />
          </SetRow>
        </SetCard>
        {text ? (
          <SetCard label="The contract as text">
            <div className="pk-set-text">
              <Textarea
                aria-label="The contract as text"
                rows={8}
                grow
                keep={wordsKey}
                value={words}
                onChange={(event) => setWords(event.currentTarget.value)}
              />
              <div className="pk-set-text__acts">
                <Button
                  variant="primary"
                  size="sm"
                  disabled={saving}
                  onClick={() =>
                    void save((was) => ({
                      ...was,
                      words,
                    })).then((went) => {
                      if (!went) return;
                      forgetKept(wordsKey);
                      setText(false);
                    })
                  }
                >
                  Save
                </Button>
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => {
                    forgetKept(wordsKey);
                    setText(false);
                  }}
                >
                  Cancel
                </Button>
              </div>
            </div>
          </SetCard>
        ) : (
          <div>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => {
                setWords(readKept<string>(wordsKey) ?? contract.words ?? "");
                setText(true);
              }}
            >
              <FileText size={14} aria-hidden="true" />
              Edit as text
            </Button>
          </div>
        )}
        <Trouble says={says} />
      </div>
    </section>
  );
}
