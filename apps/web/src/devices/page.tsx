// The devices the user added: what each does, and which config and accounts it plays.

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { getRouteApi, useNavigate } from "@tanstack/react-router";
import { ChevronDownIcon } from "lucide-react";
import { useState } from "react";
import { deviceStatus, useDevice, useNames } from "../device";
import type { Device, Named, Setup } from "../generated";
import {
  listEmulatorsOptions,
  startEmulatorMutation,
  stopEmulatorMutation,
} from "../generated/@tanstack/react-query.gen";
import { useSettings } from "../settings";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { DeleteButton } from "../ui/confirm";
import { Choice, GroupRow, NumberField, Row, Switch, TextField } from "../ui/controls";
import { Problem } from "../ui/problem";
import { Version } from "../ui/version";
import { Waiting } from "../ui/waiting";
import { Accounts, useFindAccounts } from "./accounts";
import { Alerts } from "./alerts";
import { Check } from "./check";
import { useEmulators } from "./emulators";
import { PlayButton } from "./play-button";
import { Wizard } from "./wizard";

const route = getRouteApi("/devices");

export function DevicesPage() {
  const { devices, loading, error: missing } = useDevice();
  const { settings, error, problem, setupOf, saveSetup, forgetDevice } = useSettings();
  const [open, setOpen] = useState<string | null>(null);
  const { add = false } = route.useSearch();
  const navigate = useNavigate();
  const setAdd = (next: boolean) =>
    void navigate({ to: "/devices", search: next ? { add: true } : {} });
  if (!settings || loading) return <Waiting error={error ?? missing} />;
  return (
    <div className="grid max-w-3xl gap-3">
      <Problem error={problem ?? missing} />
      {devices.map((device) => (
        <DeviceCard
          key={device.serial}
          device={device}
          configs={settings.configs}
          setup={setupOf(device.serial)}
          open={open === device.serial}
          onOpen={() => setOpen(open === device.serial ? null : device.serial)}
          onChange={(setup) => saveSetup(device.serial, setup)}
          onForget={() => forgetDevice(device.serial)}
        />
      ))}
      {!devices.length && <p className="text-muted">Nothing to play on yet</p>}
      <div className="mb-3">
        <Button variant="primary" onClick={() => setAdd(true)}>
          Add a device
        </Button>
      </div>
      <Alerts />
      <Version />
      {add && <Wizard onClose={() => setAdd(false)} />}
    </div>
  );
}

function DeviceCard({
  device,
  configs,
  setup,
  open,
  onOpen,
  onChange,
  onForget,
}: {
  device: Device;
  configs: Named[];
  setup: Setup;
  open: boolean;
  onOpen: () => void;
  onChange: (setup: Setup) => void;
  onForget: () => void;
}) {
  const { serial, ready } = device;
  const name = useNames()(serial);
  const playing = setup.accounts.filter((account) => account.on).length;
  const about = [deviceStatus(device), playing > 1 && `${playing} accounts`];
  return (
    <Card flush>
      <div className="flex items-center pr-3.5">
        <button
          type="button"
          aria-expanded={open}
          onClick={onOpen}
          className="group flex min-w-0 flex-1 items-center gap-3 rounded-xl p-3 text-left"
        >
          <span className="aspect-video h-13 shrink-0 overflow-hidden rounded-lg bg-head max-sm:hidden">
            {ready && (
              <img
                src={`/api/devices/${encodeURIComponent(serial)}/picture`}
                alt=""
                className="size-full object-cover"
              />
            )}
          </span>
          <span className="min-w-0 flex-1">
            <span className="block truncate font-semibold">{name}</span>
            <span className="block truncate text-muted">{about.filter(Boolean).join(", ")}</span>
          </span>
          <ChevronDownIcon
            aria-hidden="true"
            className="size-5 shrink-0 text-muted transition-transform group-hover:text-fg group-aria-expanded:rotate-180"
          />
        </button>
        <PlayButton device={device} />
      </div>
      {open && (
        <div className="border-t border-line p-3.5">
          <Details
            device={device}
            configs={configs}
            setup={setup}
            name={name}
            onChange={onChange}
          />
          <div className="mt-3 border-t border-line pt-3">
            <DeleteButton name={name} label="Remove device" onDelete={onForget} />
          </div>
        </div>
      )}
    </Card>
  );
}

function Details({
  device: { serial, ready, bot },
  configs,
  setup,
  name,
  onChange,
}: {
  device: Device;
  configs: Named[];
  setup: Setup;
  name: string;
  onChange: (setup: Setup) => void;
}) {
  const { accounts, minutes } = setup;
  const emulator = useEmulators().find((one) => one.device === serial);
  const busy = !ready || bot.state !== "stopped";
  const options = configs.map((config) => ({ value: config.id, label: config.name }));
  const find = useFindAccounts(serial);
  return (
    <>
      <Row label="Name">
        <span className="w-60">
          <TextField value={name} onChange={(next) => onChange({ ...setup, name: next })} />
        </span>
      </Row>
      <Row label="Config">
        <Choice
          value={setup.config ?? options[0]?.value ?? ""}
          options={options}
          onChange={(config) => onChange({ ...setup, config })}
        />
      </Row>
      {emulator && (
        <>
          <GroupRow label={emulator.running ? "The emulator is running" : "The emulator is off"}>
            <Power id={emulator.id} running={emulator.running} canStop={emulator.can_stop} />
          </GroupRow>
          <Row label="Start the emulator if it's off">
            <Switch
              checked={setup.start_emulator}
              onChange={(start_emulator) => onChange({ ...setup, start_emulator })}
            />
          </Row>
          {emulator.can_hide && (
            <Row label="Hide the emulator's window">
              <Switch
                checked={setup.hide_emulator}
                onChange={(hide_emulator) => onChange({ ...setup, hide_emulator })}
              />
            </Row>
          )}
        </>
      )}
      {accounts.filter((account) => account.on).length > 1 && (
        <Row label="Minutes per account">
          <NumberField
            value={minutes}
            min={5}
            max={1440}
            onChange={(next) => onChange({ ...setup, minutes: next })}
          />
        </Row>
      )}
      <h3 className="mt-3 mb-1 font-semibold">Accounts</h3>
      {!accounts.length && <p className="mb-2 text-muted">Plays the village that&apos;s open</p>}
      <Accounts
        setup={setup}
        configs={configs}
        onChange={(next) => onChange({ ...setup, accounts: next })}
      />
      <div className="mt-2 flex flex-wrap items-center gap-3">
        <Button
          disabled={busy && !find.isPending}
          onClick={() => find.mutate({ path: { serial } })}
        >
          {find.isPending ? "Looking" : "Find accounts"}
        </Button>
        <Problem error={find.error} />
      </div>
      <Check serial={serial} disabled={busy} />
    </>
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
