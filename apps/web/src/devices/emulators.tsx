// The emulators on the server's computer, which it can start and stop.

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { EmulatorInfo } from "../generated";
import {
  devicesOptions,
  listEmulatorsOptions,
  startEmulatorMutation,
  stopEmulatorMutation,
} from "../generated/@tanstack/react-query.gen";
import { message } from "../settings";
import { Button } from "../ui/button";
import { Card } from "../ui/card";

/** Asking them runs a program of each, so it isn't done all the time. */
const AGAIN = 30_000;

export const useEmulators = () =>
  useQuery({ ...listEmulatorsOptions(), refetchInterval: AGAIN }).data ?? [];

export function Emulators() {
  const emulators = useEmulators();
  if (!emulators.length) return null;
  return (
    <Card title="Emulators on this computer">
      <ul>
        {emulators.map((emulator) => (
          <Emulator key={emulator.id} emulator={emulator} />
        ))}
      </ul>
    </Card>
  );
}

function Emulator({
  emulator: { id, brand, title, running, can_stop },
}: {
  emulator: EmulatorInfo;
}) {
  const queries = useQueryClient();
  const onSettled = () =>
    Promise.all([
      queries.invalidateQueries({ queryKey: listEmulatorsOptions().queryKey }),
      queries.invalidateQueries({ queryKey: devicesOptions().queryKey }),
    ]);
  const start = useMutation({ ...startEmulatorMutation(), onSettled });
  const stop = useMutation({ ...stopEmulatorMutation(), onSettled });
  const error = start.error ?? stop.error;
  const path = { id };
  return (
    <li className="border-t border-line py-2 first:border-0">
      <div className="flex min-h-9 items-center gap-3">
        <div className="min-w-0 flex-1">
          <p className="truncate">{title}</p>
          <p className="text-muted">
            {brand}, {start.isPending ? "starting" : running ? "running" : "off"}
          </p>
        </div>
        {running && can_stop && !start.isPending && (
          <Button onClick={() => stop.mutateAsync({ path }).catch(() => {})}>Stop</Button>
        )}
        {(!running || start.isPending) && (
          <Button onClick={() => start.mutateAsync({ path }).catch(() => {})}>Start</Button>
        )}
      </div>
      {error && (
        <p role="alert" className="mt-1 text-danger">
          {message(error)}
        </p>
      )}
    </li>
  );
}
