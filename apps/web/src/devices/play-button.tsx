// Starts, pauses and stops a device's bot.

import { useMutation } from "@tanstack/react-query";
import { PauseIcon, PlayIcon } from "lucide-react";
import { canStart, useNames } from "../device";
import type { Device } from "../generated";
import { pauseMutation, startMutation, stopMutation } from "../generated/@tanstack/react-query.gen";
import { Button } from "../ui/button";
import { Failed } from "../ui/problem";

/** Keeps its place while the bot is stopped, so nothing moves. */
export function PauseButton({ device: { serial, bot } }: { device: Device }) {
  const name = useNames()(serial);
  const start = useMutation(startMutation());
  const pause = useMutation(pauseMutation());
  const act = bot.pausing ? start : pause;
  const label = `${bot.pausing ? "Continue" : "Pause"} ${name}`;
  return (
    <span className="relative block">
      <button
        type="button"
        aria-label={label}
        title={bot.pausing ? "Continue" : "Pause"}
        disabled={bot.state === "looking"}
        onClick={() => act.mutate({ path: { serial } })}
        className={`grid size-9 place-items-center rounded-lg border border-line bg-card transition-colors hover:bg-page disabled:opacity-50 ${bot.state === "stopped" ? "invisible" : ""}`}
      >
        {bot.pausing ? (
          <PlayIcon aria-hidden="true" className="size-4 fill-current text-accent" />
        ) : (
          <PauseIcon aria-hidden="true" className="size-4 fill-current" />
        )}
      </button>
      <Failed error={act.error} />
    </span>
  );
}

export function PlayButton({ device }: { device: Device }) {
  const { serial, bot } = device;
  const name = useNames()(serial);
  const start = useMutation(startMutation());
  const stop = useMutation(stopMutation());
  const act = (what: typeof start | typeof stop) =>
    what.mutateAsync({ path: { serial } }).catch(() => {});
  const error = start.error ?? stop.error;
  return (
    <div className="relative grid w-20 shrink-0">
      {bot.state === "stopped" ? (
        <Button
          aria-label={`Start ${name}`}
          variant="primary"
          disabled={!canStart(device)}
          onClick={() => act(start)}
        >
          Start
        </Button>
      ) : (
        <Button aria-label={`Stop ${name}`} variant="stop" onClick={() => act(stop)}>
          Stop
        </Button>
      )}
      <Failed error={error} />
    </div>
  );
}
