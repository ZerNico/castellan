// The header with the device, what its bot does, and Start or Stop.

import { useMutation } from "@tanstack/react-query";
import { Link, type LinkProps, Outlet, useNavigate } from "@tanstack/react-router";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@ui-sdk/react/select";
import { ChevronDownIcon } from "lucide-react";
import { botStatus, deviceName, useDevice } from "./device";
import type { Device } from "./generated";
import { startMutation, stopMutation } from "./generated/@tanstack/react-query.gen";
import { Button } from "./ui/button";

export function Layout() {
  const { device, devices } = useDevice();
  return (
    <div className="flex min-h-dvh flex-col">
      <header className="bg-head text-head-fg">
        <div className="mx-auto flex min-h-16 max-w-6xl items-center gap-3 px-4 py-2.5">
          <div className="min-w-0 flex-1">
            {device && <DevicePicker device={device} devices={devices} />}
            {device && (
              <p className="flex items-center gap-2 text-head-muted">
                {botStatus(device.bot)}
                {device.bot.account && <AccountName id={device.bot.account} />}
              </p>
            )}
            {!device && <p className="text-base font-semibold">coc-bot</p>}
          </div>
          {device && <PlayButton device={device} />}
        </div>
        <nav className="mx-auto flex max-w-6xl gap-1 px-4">
          <Tab
            to={device ? "/devices/$serial" : "/"}
            params={{ serial: device?.serial ?? "" }}
            exact
          >
            Live
          </Tab>
          <Tab to="/config">Config</Tab>
          <Tab to="/devices" exact>
            Devices
          </Tab>
        </nav>
      </header>
      <main className="mx-auto w-full max-w-6xl flex-1 p-4">
        <Outlet />
      </main>
    </div>
  );
}

/** The part of an account's picture with its name, which can't be read as text. */
function AccountName({ id }: { id: string }) {
  return (
    <span className="h-6 w-36 shrink-0 overflow-hidden rounded bg-white">
      <img
        src={`/api/accounts/${id}/picture`}
        alt="Account"
        className="-mt-3.5 -ml-24 h-26 w-auto max-w-none"
      />
    </span>
  );
}

function Tab({ exact = false, ...props }: LinkProps & { exact?: boolean }) {
  return (
    <Link
      activeOptions={{ exact }}
      className="rounded-t-lg px-3.5 py-2.5 text-head-muted hover:text-head-fg aria-[current=page]:bg-page aria-[current=page]:font-semibold aria-[current=page]:text-fg"
      {...props}
    />
  );
}

function DevicePicker({ device, devices }: { device: Device; devices: Device[] }) {
  const navigate = useNavigate();
  if (devices.length < 2) {
    return <p className="truncate text-base font-semibold">{deviceName(device.serial)}</p>;
  }
  return (
    <Select
      value={device.serial}
      onValueChange={(serial) => {
        if (serial) void navigate({ to: "/devices/$serial", params: { serial } });
      }}
    >
      <SelectTrigger
        aria-label="Device"
        className="flex max-w-full items-center gap-1.5 rounded text-base font-semibold"
      >
        <SelectValue className="truncate" />
        <ChevronDownIcon aria-hidden="true" className="size-4 shrink-0 text-head-muted" />
      </SelectTrigger>
      <SelectContent className="z-10 min-w-60 rounded-xl border border-line bg-card p-1 text-fg shadow-lg">
        {devices.map(({ serial, bot, ready, status }) => (
          <SelectItem
            key={serial}
            value={serial}
            label={deviceName(serial)}
            className="flex cursor-default items-center justify-between gap-6 rounded-lg px-2.5 py-2 data-highlighted:bg-tint"
          >
            <span className="truncate">{deviceName(serial)}</span>
            <span className="text-muted">{ready ? botStatus(bot) : status}</span>
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function PlayButton({ device: { serial, ready, bot } }: { device: Device }) {
  const start = useMutation(startMutation());
  const stop = useMutation(stopMutation());
  const path = { serial };
  if (bot.state === "stopped") {
    return (
      <Button variant="primary" disabled={!ready} onClick={() => start.mutateAsync({ path })}>
        Start
      </Button>
    );
  }
  return (
    <Button variant="stop" onClick={() => stop.mutateAsync({ path })}>
      Stop
    </Button>
  );
}
