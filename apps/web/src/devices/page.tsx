// The devices: which config each uses, and which of its accounts take turns.

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { AddDevice } from "./add";
import { Alerts } from "./alerts";
import { Check } from "./check";
import { Emulators, useEmulators } from "./emulators";
import { nameOf, useDevice } from "../device";
import type { Device, Named, Setup } from "../generated";
import { findAccountsMutation, settingsOptions } from "../generated/@tanstack/react-query.gen";
import { message, useSettings } from "../settings";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { Choice, NumberField, RemoveButton, Row, Switch, TextField } from "../ui/controls";
import { Sortable } from "../ui/sortable";
import { Waiting } from "../ui/waiting";

export function DevicesPage() {
  const { devices, loading } = useDevice();
  const { settings, problem, setupOf, saveSetup } = useSettings();
  if (!settings || loading) return <Waiting />;
  return (
    <div className="grid gap-3">
      {problem && (
        <p role="alert" className="text-danger">
          {problem}
        </p>
      )}
      <div className="grid items-start gap-3 lg:grid-cols-2">
        {devices.map((device) => (
          <DeviceCard
            key={device.serial}
            device={device}
            configs={settings.configs}
            setup={setupOf(device.serial)}
            onChange={(setup) => saveSetup(device.serial, setup)}
          />
        ))}
        <Emulators />
        <AddDevice />
        <Alerts />
      </div>
    </div>
  );
}

function DeviceCard({
  device: { serial, ready, bot },
  configs,
  setup,
  onChange,
}: {
  device: Device;
  configs: Named[];
  setup: Setup;
  onChange: (setup: Setup) => void;
}) {
  const { accounts, minutes } = setup;
  const emulator = useEmulators().find((one) => one.device === serial);
  const busy = !ready || bot.state !== "stopped";
  const options = configs.map(({ id, name }) => ({ value: id, label: name }));
  const fallback = options.find(({ value }) => value === setup.config) ?? options[0];
  return (
    <Card title={nameOf(serial, undefined)}>
      <Row label="Name">
        <TextField
          value={setup.name ?? nameOf(serial, undefined)}
          onChange={(name) => onChange({ ...setup, name })}
        />
      </Row>
      <Row label="Config">
        <Choice
          value={fallback?.value ?? ""}
          options={options}
          onChange={(config) => onChange({ ...setup, config })}
        />
      </Row>
      {emulator && (
        <Row label="Start the emulator if it's off">
          <Switch
            checked={setup.start_emulator}
            onChange={(start_emulator) => onChange({ ...setup, start_emulator })}
          />
        </Row>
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
      <Sortable
        label="Accounts"
        value={accounts.map(({ id }) => id)}
        name={(id) => `account ${accounts.findIndex((account) => account.id === id) + 1}`}
        onChange={(ids) =>
          onChange({
            ...setup,
            accounts: ids.flatMap((id) => accounts.find((account) => account.id === id) ?? []),
          })
        }
        render={(id) => {
          const account = accounts.find((other) => other.id === id);
          if (!account) return null;
          const set = (change: Partial<typeof account>) =>
            onChange({
              ...setup,
              accounts: accounts.map((other) =>
                other.id === id ? { ...other, ...change } : other,
              ),
            });
          const place = accounts.indexOf(account) + 1;
          return (
            <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-1 py-1.5">
              <img
                src={`/api/accounts/${id}/picture`}
                alt={`Account ${place}`}
                className={`h-14 max-w-full min-w-0 rounded-lg object-cover object-left ${account.on ? "" : "opacity-50"}`}
              />
              <div className="ml-auto flex items-center gap-2">
                {options.length > 1 && (
                  <Choice
                    label={`Config of account ${place}`}
                    value={account.config ?? ""}
                    options={[{ value: "", label: `${fallback?.label} (device)` }, ...options]}
                    onChange={(config) => set({ config: config || null })}
                  />
                )}
                <Switch
                  label={`Play account ${place}`}
                  checked={account.on}
                  onChange={(on) => set({ on })}
                />
                <RemoveButton
                  label={`Forget account ${place}`}
                  onClick={() =>
                    onChange({ ...setup, accounts: accounts.filter((other) => other !== account) })
                  }
                />
              </div>
            </div>
          );
        }}
      />
      <FindAccounts serial={serial} disabled={busy} />
      <Check serial={serial} disabled={busy} />
    </Card>
  );
}

function FindAccounts({ serial, disabled }: { serial: string; disabled: boolean }) {
  const queries = useQueryClient();
  const find = useMutation(findAccountsMutation());
  const [problem, setProblem] = useState<string | null>(null);
  const look = async () => {
    setProblem(null);
    try {
      await find.mutateAsync({ path: { serial } });
      await queries.invalidateQueries({ queryKey: settingsOptions().queryKey });
    } catch (error) {
      setProblem(message(error));
    }
  };
  return (
    <div className="mt-2 flex flex-wrap items-center gap-3">
      <Button disabled={disabled && !find.isPending} onClick={look}>
        {find.isPending ? "Looking" : "Find accounts"}
      </Button>
      {problem && (
        <p role="alert" className="text-danger">
          {problem}
        </p>
      )}
    </div>
  );
}
