// Which version runs, and getting a newer one.

import { useMutation, useQuery } from "@tanstack/react-query";
import { type ReactNode, useState } from "react";
import type { Updating } from "../generated";
import { updateMutation, versionOptions } from "../generated/@tanstack/react-query.gen";
import { message } from "../settings";
import { Button, buttonClass } from "./button";
import { Window } from "./window";

/** The server asks once a day. */
const AGAIN = 60 * 60_000;
/** While it's installed. */
const SOON = 1000;
const COMMAND = "docker compose pull && docker compose up -d";

function useVersion() {
  return useQuery({
    ...versionOptions(),
    refetchInterval: ({ state }) => (state.data?.step ? SOON : AGAIN),
  });
}

/** At the bottom of every page. */
export function Version() {
  const { data } = useVersion();
  if (!data) return null;
  return (
    <p className="text-muted">
      Castellan {data.own}
      {data.newer && (
        <>
          {", "}
          <Newer className="font-semibold text-accent-deep underline">
            {plain(data.newer.version)} is out
          </Newer>
        </>
      )}
    </p>
  );
}

/** On the header, only if there's a newer one. */
export function NewVersion() {
  const { data } = useVersion();
  if (!data?.newer) return null;
  return (
    <Newer className="flex h-7 shrink-0 items-center rounded-full bg-accent px-3 font-semibold text-white transition-colors max-sm:hidden hover:bg-accent/85">
      {data.step ? "Updating" : "Update"}
    </Newer>
  );
}

function Newer({ className, children }: { className: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" className={className} onClick={() => setOpen(true)}>
        {children}
      </button>
      {open && <Update onClose={() => setOpen(false)} />}
    </>
  );
}

function Update({ onClose }: { onClose: () => void }) {
  const { data, refetch } = useVersion();
  const update = useMutation({ ...updateMutation(), onSuccess: () => refetch() });
  if (!data?.newer) return null;
  const { newer, own, step, way } = data;
  const problem = update.error ? message(update.error) : data.problem;
  return (
    <Window title={`Castellan ${plain(newer.version)}`} onClose={onClose}>
      <p className="text-muted">
        You have {own}.{" "}
        <a
          href={newer.url}
          target="_blank"
          rel="noreferrer"
          className="font-semibold text-accent-deep underline"
        >
          What's new
        </a>
      </p>
      {way === "docker" ? (
        <code className="mt-4 block rounded-lg border border-line bg-field p-3 font-mono text-sm select-all">
          {COMMAND}
        </code>
      ) : (
        <div className="mt-4 flex min-h-10 items-center justify-between gap-4">
          <p
            role="status"
            className={`min-w-0 break-words ${problem && !step ? "text-danger" : "text-muted"}`}
          >
            {step
              ? doing(step)
              : (problem ?? (way === "install" && "Running attacks finish first"))}
          </p>
          {way === "install" ? (
            <Button
              variant="primary"
              disabled={!!step}
              onClick={() => update.mutateAsync({}).catch(() => {})}
            >
              Update
            </Button>
          ) : (
            <a href={newer.url} target="_blank" rel="noreferrer" className={buttonClass("primary")}>
              Download
            </a>
          )}
        </div>
      )}
    </Window>
  );
}

function doing(step: Updating) {
  switch (step.type) {
    case "downloading":
      return `Downloading, ${step.done}%`;
    case "finishing":
      return "Waiting for the bots to finish";
    case "installing":
      return "Installing, Castellan starts again";
  }
}

const plain = (version: string) => version.replace(/^v/, "");
