// What counts for a whole device, and what's rarely needed: finding accounts, a check, and its
// emulator.

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNames } from "../device";
import type { Device } from "../generated";
import {
  listEmulatorsOptions,
  startEmulatorMutation,
  stopEmulatorMutation,
} from "../generated/@tanstack/react-query.gen";
import { useSettings } from "../settings";
import { Button } from "../ui/button";
import { DeleteButton } from "../ui/confirm";
import { GroupRow, Row, Switch, TextField } from "../ui/controls";
import { Problem } from "../ui/problem";
import { Window } from "../ui/window";
import { Check } from "./check";
import { useEmulators } from "./emulators";
import { useFindAccounts } from "./find-accounts";
import { Times } from "./times";

export function DeviceWindow({
  device: { serial, ready, bot },
  onClose,
}: {
  device: Device;
  onClose: () => void;
}) {
  const { setupOf, problem, saveDevice, forgetDevice } = useSettings();
  const name = useNames()(serial);
  const emulator = useEmulators().find((one) => one.device === serial);
  const find = useFindAccounts(serial);
  const setup = setupOf(serial);
  const busy = !ready || bot.state !== "stopped";
  const save = (change: Parameters<typeof saveDevice>[1]) => saveDevice(serial, change);
  return (
    <Window title={name} onClose={onClose}>
      <Problem error={problem} />
      <div>
        <Row label="Name">
          <span className="w-60 min-w-0">
            <TextField value={name} onChange={(next) => save({ name: next })} />
          </span>
        </Row>
        <Times serial={serial} />
        <Row label="Update the game automatically">
          <Switch checked={setup.update_game} onChange={(update_game) => save({ update_game })} />
        </Row>
        {emulator && (
          <>
            <GroupRow label={emulator.running ? "Emulator running" : "Emulator off"}>
              <Power id={emulator.id} running={emulator.running} canStop={emulator.can_stop} />
            </GroupRow>
            <Row label="Start emulator automatically">
              <Switch
                checked={setup.start_emulator}
                onChange={(start_emulator) => save({ start_emulator })}
              />
            </Row>
            {emulator.can_hide && (
              <Row label="Hide emulator window">
                <Switch
                  checked={setup.hide_emulator}
                  onChange={(hide_emulator) => save({ hide_emulator })}
                />
              </Row>
            )}
          </>
        )}
      </div>
      <Check serial={serial} disabled={busy} running={bot.state !== "stopped"}>
        <Button
          disabled={busy && !find.isPending}
          onClick={() => find.mutate({ path: { serial } })}
        >
          {find.isPending ? "Searching" : "Find accounts"}
        </Button>
      </Check>
      <Problem error={find.error} />
      <div className="mt-3 border-t border-line pt-3">
        <DeleteButton
          name={name}
          label="Remove device"
          onDelete={() => {
            forgetDevice(serial);
            onClose();
          }}
        />
      </div>
    </Window>
  );
}

/** Starts or stops an emulator. */
function Power({ id, running, canStop }: { id: string; running: boolean; canStop: boolean }) {
  const queries = useQueryClient();
  const onSettled = () => queries.invalidateQueries({ queryKey: listEmulatorsOptions().queryKey });
  const start = useMutation({ ...startEmulatorMutation(), onSettled });
  const stop = useMutation({ ...stopEmulatorMutation(), onSettled });
  const act = running ? stop : start;
  if (running && !canStop) return null;
  return (
    <span className="flex items-center gap-3">
      <Problem error={act.error} />
      <Button onClick={() => act.mutateAsync({ path: { id } }).catch(() => {})}>
        {running ? "Stop" : start.isPending ? "Starting" : "Start"}
      </Button>
    </span>
  );
}
