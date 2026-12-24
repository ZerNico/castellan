// What counts for a whole device, and what's rarely needed: finding accounts, a check, and its
// emulator.

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNames } from "../device";
import type { Breaks, Device } from "../generated";
import {
  listEmulatorsOptions,
  startEmulatorMutation,
  stopEmulatorMutation,
} from "../generated/@tanstack/react-query.gen";
import { useSettings } from "../settings";
import { Button } from "../ui/button";
import { DeleteButton } from "../ui/confirm";
import { GroupRow, NumberField, RangeField, Row, Switch, TextField } from "../ui/controls";
import { Problem } from "../ui/problem";
import { useLast } from "../ui/remember";
import { Window } from "../ui/window";
import { Check } from "./check";
import { useEmulators } from "./emulators";
import { useFindAccounts } from "./find-accounts";

const RESTART = 6;
const BREAKS: Breaks = { play: { from: 60, to: 120 }, rest: { from: 10, to: 30 } };
const MINUTES = { min: 1, max: 1440 };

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
  const { minutes, breaks, restart } = setup;
  const lastBreaks = useLast(breaks, BREAKS);
  const lastRestart = useLast(restart, RESTART);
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
        {setup.accounts.length > 1 && (
          <Row label="Minutes per account">
            <NumberField
              value={minutes}
              min={5}
              max={1440}
              onChange={(next) => save({ minutes: next })}
            />
          </Row>
        )}
        <Row label="Take breaks">
          <Switch
            checked={breaks !== null}
            onChange={(on) => save({ breaks: on ? lastBreaks : null })}
          />
        </Row>
        {breaks && (
          <>
            <Row label="Minutes to play">
              <RangeField
                label="Minutes to play"
                {...MINUTES}
                value={breaks.play}
                onChange={(play) => save({ breaks: { ...breaks, play } })}
              />
            </Row>
            <Row label="Minutes to rest">
              <RangeField
                label="Minutes to rest"
                {...MINUTES}
                value={breaks.rest}
                onChange={(rest) => save({ breaks: { ...breaks, rest } })}
              />
            </Row>
          </>
        )}
        <Row label="Restart the game regularly">
          <Switch
            checked={restart !== null}
            onChange={(on) => save({ restart: on ? lastRestart : null })}
          />
        </Row>
        {restart !== null && (
          <Row label="Hours between restarts">
            <NumberField
              value={restart}
              min={1}
              max={48}
              onChange={(next) => save({ restart: next })}
            />
          </Row>
        )}
        {emulator && (
          <>
            <GroupRow label={emulator.running ? "The emulator is running" : "The emulator is off"}>
              <Power id={emulator.id} running={emulator.running} canStop={emulator.can_stop} />
            </GroupRow>
            <Row label="Start the emulator if it's off">
              <Switch
                checked={setup.start_emulator}
                onChange={(start_emulator) => save({ start_emulator })}
              />
            </Row>
            {emulator.can_hide && (
              <Row label="Hide the emulator's window">
                <Switch
                  checked={setup.hide_emulator}
                  onChange={(hide_emulator) => save({ hide_emulator })}
                />
              </Row>
            )}
          </>
        )}
      </div>
      <Check serial={serial} disabled={busy}>
        <Button
          disabled={busy && !find.isPending}
          onClick={() => find.mutate({ path: { serial } })}
        >
          {find.isPending ? "Looking in the game" : "Find accounts"}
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
