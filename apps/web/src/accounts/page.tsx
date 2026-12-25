// The accounts by their devices: what each does or why not, and what it won today.

import { useMutation, useQuery } from "@tanstack/react-query";
import { getRouteApi, Link, useNavigate } from "@tanstack/react-router";
import { ChevronRightIcon, EllipsisIcon, PlayIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import { canStart, deviceStatus, useDevice, useNames } from "../device";
import { PlayButton } from "../devices/play-button";
import { Status } from "../devices/status";
import { DeviceWindow } from "../devices/window";
import { Wizard } from "../devices/wizard";
import type { Account, Device, Loot, Settings } from "../generated";
import { daysOptions, playNowMutation } from "../generated/@tanstack/react-query.gen";
import { Crews } from "../live/works";
import { useSettings } from "../settings";
import { AccountPicture, useAccountLabel } from "../ui/account";
import { Amount } from "../ui/amount";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { DeleteButton } from "../ui/confirm";
import { Switch } from "../ui/controls";
import { Problem } from "../ui/problem";
import { Waiting } from "../ui/waiting";
import { Twin } from "./twin";
import { accountStatus, lootToday } from "./status";

const route = getRouteApi("/accounts");

export function AccountsPage() {
  const { devices, loading, error: missing } = useDevice();
  const { settings, error, setupOf } = useSettings();
  const [open, setOpen] = useState<string | null>(null);
  const { add = false } = route.useSearch();
  const navigate = useNavigate();
  const setAdd = (next: boolean) =>
    void navigate({ to: "/accounts", search: next ? { add: true } : {} });
  if (!settings || loading) return <Waiting error={error ?? missing} />;
  const shown = devices.find(({ serial }) => serial === open);
  return (
    <div className="grid max-w-4xl grid-cols-[minmax(0,1fr)] gap-3">
      <Problem error={missing} />
      {devices.map((device) => (
        <DeviceCard
          key={device.serial}
          device={device}
          accounts={setupOf(device.serial).accounts}
          onOpen={() => setOpen(device.serial)}
        />
      ))}
      {!devices.length && <p className="text-muted">No devices</p>}
      <div>
        <Button variant="primary" onClick={() => setAdd(true)}>
          Add a device
        </Button>
      </div>
      <Unused settings={settings} />
      {shown && <DeviceWindow device={shown} onClose={() => setOpen(null)} />}
      {add && <Wizard onClose={() => setAdd(false)} />}
    </div>
  );
}

function DeviceCard({
  device,
  accounts,
  onOpen,
}: {
  device: Device;
  accounts: Account[];
  onOpen: () => void;
}) {
  const { serial, ready } = device;
  const { addDevice } = useSettings();
  const name = useNames()(serial);
  const [only, ...more] = accounts;
  // With a single one, the device and its village are the same thing.
  const single = only?.on && !more.length ? only : undefined;
  return (
    <Card flush>
      <div className="flex items-center gap-3 p-3">
        <Link
          to="/devices/$serial"
          params={{ serial }}
          aria-label={`${name}, live`}
          className="aspect-video h-13 shrink-0 overflow-hidden rounded-lg bg-head max-sm:hidden"
        >
          {ready && (
            <img
              src={`/api/devices/${encodeURIComponent(serial)}/picture`}
              alt=""
              className="size-full object-cover"
            />
          )}
        </Link>
        {single ? (
          <AccountLink account={single} device={device} title={name} />
        ) : (
          <div className="min-w-0 flex-1">
            <h2 className="truncate font-semibold">{name}</h2>
            <Status device={device} />
          </div>
        )}
        <button
          type="button"
          aria-label={`Device ${name}`}
          onClick={onOpen}
          className="grid size-9 shrink-0 place-items-center rounded-lg text-muted hover:bg-page hover:text-fg"
        >
          <EllipsisIcon aria-hidden="true" className="size-4.5" />
        </button>
        <PlayButton device={device} />
      </div>
      {single?.twin && (
        <div className="border-t border-line p-3">
          <Twin account={single} />
        </div>
      )}
      {!single && (
        <ul>
          {accounts.map((account) => (
            <AccountRow key={account.id} account={account} device={device} />
          ))}
        </ul>
      )}
      {!accounts.length && (
        <div className="flex flex-wrap items-center gap-3 border-t border-line p-3">
          <span className="flex-1 text-muted">No accounts</span>
          <Button onClick={() => addDevice(serial)}>Use the current village</Button>
          <Button onClick={onOpen}>Find accounts</Button>
        </div>
      )}
    </Card>
  );
}

function AccountRow({ account, device }: { account: Account; device: Device }) {
  const { saveAccount } = useSettings();
  const label = useAccountLabel()(account.id);
  return (
    <li className="grid gap-2 border-t border-line px-3 py-2.5">
      <div className="flex items-center gap-3">
        <AccountLink account={account} device={device} />
        {/* Always as wide, whoever plays. */}
        <span className="grid h-9 w-9 shrink-0 place-items-center">
          {account.on && <PlayNow account={account} device={device} />}
        </span>
        <Switch
          label={`Play ${label}`}
          checked={account.on}
          onChange={(on) => saveAccount(account, { on })}
        />
      </div>
      <Twin account={account} />
    </li>
  );
}

/** Lets an account play as soon as the bot is done with another one. */
function PlayNow({
  account: { id },
  device: { bot, ready, status },
}: {
  account: Account;
  device: Device;
}) {
  const play = useMutation(playNowMutation());
  const label = useAccountLabel()(id);
  if (bot.account === id) return null;
  if (bot.next === id) return <span className="font-semibold">Next</span>;
  return (
    <button
      type="button"
      title="Play now"
      aria-label={`Play now: ${label}`}
      disabled={!canStart({ ready, status })}
      onClick={() => play.mutate({ path: { id } })}
      className="grid size-9 place-items-center rounded-lg text-accent-deep hover:bg-tint disabled:opacity-40"
    >
      <PlayIcon aria-hidden="true" className="size-4.5" />
    </button>
  );
}

/** Opens an account's settings. */
function AccountLink({
  account,
  device,
  title,
}: {
  account: Account;
  device: Device;
  /** Instead of its own name. */
  title?: string;
}) {
  const { settings } = useSettings();
  const label = useAccountLabel()(account.id);
  const { data: days = [] } = useQuery(daysOptions());
  const loot = lootToday(days, account.id);
  const shared = settings?.configs.find(({ id }) => id === account.config)?.name;
  const status = accountStatus(account, device) ?? (title ? deviceStatus(device) : null);
  const name = title ?? account.name ?? (account.open ? "Current village" : null);
  // The only one of a device also tells what's wrong with it.
  const problem = title ? device.bot.problem : null;
  // Whose it is, below the device's name. A picture if nobody named it.
  const village =
    title && account.name ? (
      <span className="truncate text-fg">{account.name}</span>
    ) : !account.open && !account.name ? (
      <AccountPicture id={account.id} />
    ) : null;
  const about = [status, shared].filter(Boolean).join(", ");
  return (
    <div className="group relative flex min-w-0 flex-1 items-center gap-3">
      <span className={`min-w-0 flex-1 ${account.on ? "" : "text-muted"}`}>
        <span className="flex min-w-0 items-center gap-2">
          {name && <span className="truncate font-semibold">{name}</span>}
          {!title && village}
        </span>
        {title && village && (
          <span className="flex h-5 min-w-0 items-center sm:hidden">{village}</span>
        )}
        {/* One line, also without a status. */}
        {problem ? (
          <span className="relative z-10 flex w-fit max-w-full">
            <Status device={device} />
          </span>
        ) : (
          <span className="flex h-5 min-w-0 items-center gap-2 text-muted">
            {title && village && <span className="flex min-w-0 max-sm:hidden">{village}</span>}
            <span className="truncate">{about}</span>
          </span>
        )}
        <span className="flex h-5 items-center gap-x-3 overflow-hidden text-muted sm:hidden">
          <Crews account={account.id} />
        </span>
        <span className="flex h-5 items-center overflow-hidden text-muted sm:hidden">
          <Won loot={loot} brief />
        </span>
      </span>
      <span className="grid shrink-0 justify-items-end text-muted max-sm:hidden">
        <span className="flex h-5 items-center gap-3">
          <Crews account={account.id} />
        </span>
        <span className="flex h-5 items-center">
          <Won loot={loot} />
        </span>
      </span>
      {/* All of the row opens them, except a problem. */}
      <Link
        to="/accounts/$id"
        params={{ id: account.id }}
        aria-label={`Settings of ${label}`}
        className="flex shrink-0 items-center gap-1 text-muted group-hover:text-fg after:absolute after:inset-0 after:rounded-lg"
      >
        <span className="max-sm:sr-only">Settings</span>
        <ChevronRightIcon aria-hidden="true" className="size-5" />
      </Link>
    </div>
  );
}

const Won = ({
  loot: { gold, elixir, dark_elixir },
  brief = false,
}: {
  loot: Loot;
  /** Only what fits on a phone. */
  brief?: boolean;
}) => (
  <span className="flex gap-x-3" title="Won today">
    <Amount of="gold" value={gold} brief={brief} />
    <Amount of="elixir" value={elixir} brief={brief} />
    {dark_elixir !== null && !brief && <Amount of="dark_elixir" value={dark_elixir} />}
  </span>
);

/** Shared settings stay when their last account goes. */
function Unused({ settings: { configs, devices } }: { settings: Settings }): ReactNode {
  const { removeConfig } = useSettings();
  const used = new Set(
    Object.values(devices).flatMap(({ accounts }) => accounts.map(({ config }) => config)),
  );
  const unused = configs.filter(({ id }) => !used.has(id));
  if (!unused.length) return null;
  return (
    <Card title="Unused settings">
      <ul>
        {unused.map(({ id, name }) => (
          <li
            key={id}
            className="flex min-h-12 items-center justify-between gap-3 border-t border-line first:border-0"
          >
            <span className="truncate">{name}</span>
            <DeleteButton name={name ?? ""} onDelete={() => removeConfig(id)} />
          </li>
        ))}
      </ul>
    </Card>
  );
}
