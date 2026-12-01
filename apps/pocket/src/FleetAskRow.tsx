// One of Fleet's own asks in To review: main is red, the disk is short, a pull request is new, a repository is in no
// project. It belongs to no Job, so it has no Job bar. Its row is drawn as a Job's question row is, its options are the
// buttons, and a pick that started a Job leaves Open in their place.

import { useRef, useState } from "react";
import { CircleX, Folder, GitPullRequest, HardDrive, type LucideIcon } from "lucide-react";

import { WaitingAsk } from "./cards";
import { Button } from "./kit/components/primitives/Button/Button";
import { Tooltip } from "./kit/components/primitives/Tooltip/Tooltip";
import { bodyOf } from "./jobState";
import { refusal } from "./client";
import { answersOn, leave, type FleetEntry } from "./reviewList";
import { go, jobPath } from "./router";
import { Trouble } from "./ui";
import type { FleetAskKind } from "./wire";

const KINDS: Record<
  FleetAskKind,
  {
    glyph: LucideIcon;
    said: string;
  }
> = {
  red_main: {
    glyph: CircleX,
    said: "Red main",
  },
  short_disk: {
    glyph: HardDrive,
    said: "Disk",
  },
  new_pull_request: {
    glyph: GitPullRequest,
    said: "Pull request",
  },
  repository_in_no_project: {
    glyph: Folder,
    said: "Project",
  },
};

export function FleetAskRow({ entry, several }: { entry: FleetEntry; several: boolean }) {
  const { mac, ask, started } = entry;
  const { row } = ask;
  const { glyph: Glyph, said } = KINDS[ask.kind];
  const [says, setSays] = useState("");
  const sending = useRef(false);
  const choices =
    row.act.kind === "answer"
      ? row.act.options.map((option, choice) => ({
          label: option.label,
          ...(option.description === undefined
            ? {}
            : {
                description: option.description,
              }),
          choice,
        }))
      : [];
  const pick = async ({ choice }: { choice?: number }): Promise<boolean> => {
    if (choice === undefined || sending.current) return false;
    sending.current = true;
    setSays("");
    try {
      await answersOn(mac.machine).answerFleetAsk(entry, choice);
      return true;
    } catch (why) {
      setSays(bodyOf(why).message ?? refusal(why, mac.machine));
      return false;
    } finally {
      sending.current = false;
    }
  };
  const macName = mac.machine.name || new URL(mac.machine.origin).hostname;
  return (
    <li className="pk-rv-row">
      <article className="pk-bc pk-rv" data-kind={ask.kind} aria-label={row.text}>
        <div className="pk-bc__head" data-stand="asking">
          <div className="pk-bc__top">
            <Tooltip label={said}>
              <span
                className="pk-bc__tile pk-rv__tile"
                data-kind={ask.kind}
                role="img"
                aria-label={said}
              >
                <Glyph size={16} strokeWidth={2} aria-hidden />
              </span>
            </Tooltip>
            <span className="pk-bc__title">{row.text}</span>
            {several ? <span className="pk-rv__mac">{macName}</span> : null}
          </div>
        </div>
        {ask.why === undefined || ask.why === "" ? null : <p className="pk-rv__why">{ask.why}</p>}
        <div className="pk-rv__body">
          {started === undefined ? (
            <WaitingAsk
              text={row.text}
              choices={choices}
              words={false}
              keep={`pocket:${mac.machine.origin}:fleet_ask:${row.id}`}
              headed
              answer={pick}
            />
          ) : (
            <div className="pk-choices" role="group" aria-label="Options">
              <Button
                variant="secondary"
                onClick={() => {
                  leave(mac.machine.origin, row.id);
                  go(jobPath(mac.machine.origin, started));
                }}
              >
                Open
              </Button>
            </div>
          )}
        </div>
        <Trouble says={says} />
      </article>
    </li>
  );
}
