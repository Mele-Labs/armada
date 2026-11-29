// Dispatch: a line of text, the pictures and files attached, and a repository, sent to the Mac that serves that
// repository. With more than one Mac paired, each repository names its Mac.

import { type ClipboardEvent, useEffect, useRef, useState } from "react";
import { Paperclip } from "lucide-react";
import { AttachmentTray } from "./kit/components/compositions/SessionComposer/AttachmentTray";
import type { ComposerFile } from "./kit/components/compositions/SessionComposer/SessionComposer";
import { Button } from "./kit/components/primitives/Button/Button";
import { Textarea } from "./kit/components/primitives/Textarea/Textarea";
import { forgetKept } from "./kit/components/keep";

import { call, getJson, refusal } from "./client";
import { loadLists, start, useFleet } from "./fleet";
import type { DispatchBody, RepositoriesBody } from "./gateway";
import type { Machine } from "./machines";
import { go } from "./router";
import { Band, Trouble } from "./ui";
import { uploadsOf } from "./uploads";

type Choice = {
  machine: Machine;
  repository: string;
};

const KEEP = "pocket:dispatch";
const NOTHING_DRAWN: readonly never[] = [];

export function Dispatch() {
  const fleet = useFleet();
  const [choices, setChoices] = useState<Choice[]>([]);
  const [picked, setPicked] = useState<Choice | undefined>(undefined);
  const [line, setLine] = useState("");
  const [trouble, setTrouble] = useState("");
  const [files, setFiles] = useState<ComposerFile[]>([]);
  const picker = useRef<HTMLInputElement>(null);
  const counter = useRef(0);
  const attach = (picked: readonly File[]) => {
    if (picked.length === 0) return;
    setFiles((was) => [
      ...was,
      ...picked.map((file) => ({
        id: `f${String((counter.current += 1))}`,
        name: file.name === "" ? "Pasted file" : file.name,
        file,
        ...(file.type.startsWith("image/")
          ? {
              src: URL.createObjectURL(file),
            }
          : {}),
      })),
    ]);
  };
  // A pasted screenshot is attached; pasted words go into the box as they would.
  const onPaste = (event: ClipboardEvent) => {
    const pasted = [
      ...event.clipboardData.files,
    ];
    if (pasted.length === 0) return;
    event.preventDefault();
    attach(pasted);
  };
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
  const send = async () => {
    if (picked === undefined) return;
    setTrouble("");
    try {
      const attachments = await uploadsOf(files);
      const body: DispatchBody = {
        text: line.trim(),
        repository: picked.repository,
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
      return;
    }
    // Leaving unmounts the box in this same batch, before an emptied value could forget the text.
    forgetKept(KEEP);
    void loadLists(picked.machine.origin);
    go("/");
  };
  return (
    <section className="pk-screen" aria-label="Dispatch">
      <Band title="Dispatch" onBack={() => go("/")} back="Home" />
      <div className="pk-body">
        <Textarea
          keep={KEEP}
          rows={3}
          aria-label="Job"
          placeholder="Job"
          value={line}
          autoCapitalize="sentences"
          onChange={(event) => setLine(event.target.value)}
          onPaste={onPaste}
        />
        <div className="pk-attach">
          <input
            ref={picker}
            type="file"
            multiple
            hidden
            aria-label="Files to attach"
            onChange={(event) => {
              attach([
                ...(event.target.files ?? []),
              ]);
              event.target.value = "";
            }}
          />
          <Button variant="secondary" size="sm" onClick={() => picker.current?.click()}>
            <Paperclip size={14} aria-hidden="true" />
            Attach
          </Button>
          {files.length === 0 ? null : (
            <AttachmentTray
              files={files}
              drawn={NOTHING_DRAWN}
              onRemoveFile={(id) => setFiles((was) => was.filter((one) => one.id !== id))}
              onRemoveDrawn={() => undefined}
            />
          )}
        </div>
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
      <footer className="pk-bar">
        <Button
          variant="primary"
          className="pk-big"
          disabled={line.trim() === "" || picked === undefined}
          onClick={() => void send()}
        >
          Dispatch
        </Button>
      </footer>
    </section>
  );
}
