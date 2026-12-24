// The header with the device, what its bot does, and Start or Stop.

import { useMutation, useQuery } from "@tanstack/react-query";
import {
  Link,
  type LinkProps,
  Outlet,
  useLocation,
  useMatches,
  useNavigate,
  useParams,
} from "@tanstack/react-router";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@ui-sdk/react/select";
import { ChevronDownIcon } from "lucide-react";
import { useEffect } from "react";
import { chooseDevice, deviceStatus, useDevice, useNames } from "./device";
import { onlineKey } from "./events";
import type { Device } from "./generated";
import { startMutation, stopMutation } from "./generated/@tanstack/react-query.gen";
import { AccountName } from "./ui/account";
import { Amount } from "./ui/amount";
import { Button } from "./ui/button";
import { Problem } from "./ui/problem";

export function Layout() {
  const { device, devices } = useDevice();
  const title = useMatches({ select: (matches) => matches.at(-1)?.staticData.title });
  useEffect(() => {
    document.title = title ? `${title} – Castellan` : "Castellan";
  }, [title]);
  const pathname = useLocation({ select: (location) => location.pathname });
  return (
    <div className="flex min-h-dvh flex-col">
      <header className="bg-head text-head-fg">
        <div className="mx-auto flex min-h-16 max-w-6xl items-center gap-3 px-4 py-2.5">
          <img src="/icon.svg" alt="Castellan" className="-ml-1 size-9 shrink-0" />
          <div className="min-w-0 flex-1">
            {devices.length > 0 && <DevicePicker device={device} devices={devices} />}
            {device && (
              <p className="flex min-w-0 items-center gap-2 text-head-muted">
                <span className="truncate">{deviceStatus(device)}</span>
                {device.bot.account && <AccountName id={device.bot.account} />}
              </p>
            )}
            {!devices.length && <p className="text-base font-semibold">No device</p>}
          </div>
          {device?.bot.stored && (
            <div className="grid shrink-0 justify-items-end leading-5">
              <Amount of="gold" value={device.bot.stored.gold} />
              <Amount of="elixir" value={device.bot.stored.elixir} />
            </div>
          )}
          {device && <PlayButton device={device} />}
        </div>
        <nav className="mx-auto flex max-w-6xl gap-1 px-4">
          <Tab
            // The start page shows a device, too.
            to={device && pathname !== "/" ? "/devices/$serial" : "/"}
            params={{ serial: device?.serial ?? "" }}
            exact
          >
            Live
          </Tab>
          <Tab to="/attacks">Attacks</Tab>
          <Tab to="/config">Config</Tab>
          <Tab to="/scripts">Scripts</Tab>
          <Tab to="/devices" exact>
            Devices
          </Tab>
        </nav>
      </header>
      <Lost />
      <main className="mx-auto w-full max-w-6xl flex-1 p-4">
        <h1 className="sr-only">{title}</h1>
        <Outlet />
      </main>
    </div>
  );
}

/** Says that what's shown may be old. */
function Lost() {
  const { data: online } = useQuery({
    queryKey: onlineKey,
    queryFn: () => true,
    enabled: false,
  });
  if (online !== false) return null;
  return (
    <p
      role="status"
      className="fixed inset-x-0 bottom-0 z-30 animate-late bg-danger px-4 py-2 text-center font-semibold text-field"
    >
      Connection lost, trying again
    </p>
  );
}

function Tab({ exact = false, ...props }: LinkProps & { exact?: boolean }) {
  return (
    <Link
      activeOptions={{ exact }}
      className="rounded-t-lg px-3.5 py-2.5 text-head-muted max-sm:px-2.5 hover:text-head-fg aria-[current=page]:bg-page aria-[current=page]:font-semibold aria-[current=page]:text-fg"
      {...props}
    />
  );
}

function DevicePicker({ device, devices }: { device: Device | undefined; devices: Device[] }) {
  const navigate = useNavigate();
  const isLive = useParams({ strict: false }).serial !== undefined;
  const pathname = useLocation({ select: (location) => location.pathname });
  const nameOf = useNames();
  if (device && devices.length < 2) {
    return <p className="truncate text-base font-semibold">{nameOf(device.serial)}</p>;
  }
  return (
    <Select
      value={device?.serial ?? null}
      placeholder="Choose a device"
      items={devices.map(({ serial }) => ({ value: serial, label: nameOf(serial) }))}
      onValueChange={(serial) => {
        if (!serial) return;
        chooseDevice(serial);
        // Other pages stay open.
        if (isLive || pathname === "/") {
          void navigate({ to: "/devices/$serial", params: { serial } });
        }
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
        {devices.map(({ serial, ...state }) => (
          <SelectItem
            key={serial}
            value={serial}
            label={nameOf(serial)}
            className="flex cursor-default items-center justify-between gap-6 rounded-lg px-2.5 py-2 data-highlighted:bg-tint"
          >
            <span className="truncate">{nameOf(serial)}</span>
            <span className="text-muted">{deviceStatus(state)}</span>
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function PlayButton({ device: { serial, ready, bot } }: { device: Device }) {
  const start = useMutation(startMutation());
  const stop = useMutation(stopMutation());
  const act = (what: typeof start | typeof stop) =>
    what.mutateAsync({ path: { serial } }).catch(() => {});
  const error = start.error ?? stop.error;
  return (
    <div className="relative shrink-0">
      {bot.state === "stopped" ? (
        <Button variant="primary" disabled={!ready} onClick={() => act(start)}>
          Start
        </Button>
      ) : (
        <Button variant="stop" onClick={() => act(stop)}>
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
