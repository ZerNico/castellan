// Starts and stops a device's bot.

import { useMutation } from "@tanstack/react-query";
import { canStart, useNames } from "../device";
import type { Device } from "../generated";
import { startMutation, stopMutation } from "../generated/@tanstack/react-query.gen";
import { Button } from "../ui/button";
import { Problem } from "../ui/problem";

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
      {error && (
        <div className="absolute top-full right-0 z-20 mt-2 w-60 rounded-lg border border-line bg-card p-3 shadow-lg">
          <Problem error={error} />
        </div>
      )}
    </div>
  );
}
