// The accounts by their devices: what each does or why not, and what it won today.

import { useMutation, useQuery } from "@tanstack/react-query";
import { getRouteApi, Link, useNavigate } from "@tanstack/react-router";
import { ChevronRightIcon, EllipsisIcon, PlayIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import { canStart, useDevice, useNames } from "../device";
import { PauseButton, PlayButton } from "../devices/play-button";
import { Status } from "../devices/status";
import { Welcome } from "../devices/welcome";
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
import { Failed, Problem } from "../ui/problem";
import { Waiting } from "../ui/waiting";
import { Twin } from "./twin";
import { accountStatus, lootToday } from "./status";

const route = getRouteApi("/accounts");

export function AccountsPage() {
  const { devices, loading, error: missing } = useDevice();
  const { settings, error, setupOf } = useSettings();
  const [open, setOpen] = useState<string | null>(null);
  const { add = false, emulator } = route.useSearch();
  const navigate = useNavigate();
  const setAdd = (next: boolean) =>
    void navigate({ to: "/accounts", search: next ? { add: true } : {} });
  if (!settings || loading) return <Waiting error={error ?? missing} />;
  const shown = devices.find(({ serial }) => serial === open);
  return (
    <>
      {!devices.length && !missing ? (
        <Welcome />
      ) : (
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
          <div>
            <Button variant="primary" onClick={() => setAdd(true)}>
              Add a device
            </Button>
          </div>
          <Unused settings={settings} />
          {shown && <DeviceWindow device={shown} onClose={() => setOpen(null)} />}
        </div>
      )}
      {/* Beside both, so it stays while the first device appears behind it. */}
      {add && <Wizard emulator={emulator} onClose={() => setAdd(false)} />}
    </>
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
        <div className="min-w-0 flex-1">
          <h2 className="truncate font-semibold">{name}</h2>
          {device.bot.account && !device.bot.problem && !device.bot.pausing ? (
            // What it does is told below, by the account.
            <p className="h-5 truncate text-muted">Running</p>
          ) : (
            <Status device={device} />
          )}
        </div>
        <span className="max-sm:hidden">
          <PauseButton device={device} />
        </span>
        <PlayButton device={device} />
        <button
          type="button"
          aria-label={`Device ${name}`}
          onClick={onOpen}
          className="grid size-9 shrink-0 place-items-center rounded-lg text-muted hover:bg-page hover:text-fg"
        >
          <EllipsisIcon aria-hidden="true" className="size-4.5" />
        </button>
      </div>
      <ul>
        {accounts.map((account) => (
          <AccountRow key={account.id} account={account} device={device} />
        ))}
      </ul>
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

/** The whole row opens the account's settings, except for its buttons. */
function AccountRow({ account, device }: { account: Account; device: Device }) {
  const { settings, saveAccount } = useSettings();
  const label = useAccountLabel()(account.id);
  const { data: days = [] } = useQuery(daysOptions());
  const loot = lootToday(days, account.id);
  const shared = settings?.configs.find(({ id }) => id === account.config)?.name;
  const about = [accountStatus(account, device), shared].filter(Boolean).join(", ");
  const name = account.name ?? (account.open ? "Current village" : null);
  return (
    <li className="grid grid-cols-[minmax(0,1fr)] gap-2 border-t border-line px-3 py-2.5">
      <div className="group relative flex items-center gap-3">
        <div className={`min-w-0 flex-1 ${account.on ? "" : "text-muted"}`}>
          <p className="flex min-w-0 items-center font-semibold">
            {name ? <span className="truncate">{name}</span> : <AccountPicture id={account.id} />}
          </p>
          {/* One line, also without a status. */}
          <p className="h-5 truncate text-muted">{about}</p>
          <div className="grid grid-cols-[3.25rem_5rem_5rem] text-muted *:first:col-start-2 sm:hidden">
            <Crews account={account.id} />
            <span className="col-start-1">Today</span>
            <Won loot={loot} brief />
          </div>
        </div>
        {/* In columns, so they line up from one account to the next. */}
        <div className="grid shrink-0 grid-cols-[3.5rem_7rem_7rem_5.5rem] gap-y-0.5 text-muted *:first:col-start-2 max-sm:hidden">
          <Crews account={account.id} />
          <span className="col-start-1">Today</span>
          <Won loot={loot} />
        </div>
        {/* Always as wide, whoever plays. */}
        <span className="relative z-10 grid size-9 shrink-0 place-items-center">
          {account.on && <PlayNow account={account} device={device} />}
        </span>
        <span className="relative z-10 flex">
          <Switch
            label={`Play ${label}`}
            checked={account.on}
            onChange={(on) => saveAccount(account, { on })}
          />
        </span>
        <Link
          to="/accounts/$id"
          params={{ id: account.id }}
          aria-label={`Settings of ${label}`}
          className="grid size-9 shrink-0 place-items-center text-muted group-hover:text-fg after:absolute after:inset-0 after:rounded-lg"
        >
          <ChevronRightIcon aria-hidden="true" className="size-5" />
        </Link>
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
    <>
      <Failed error={play.error} />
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
    </>
  );
}

/** What an account won today, each in a column. */
function Won({
  loot: { gold, elixir, dark_elixir },
  brief = false,
}: {
  loot: Loot;
  /** Only what fits on a phone. */
  brief?: boolean;
}) {
  return (
    <>
      <Amount of="gold" value={gold} brief={brief} />
      <Amount of="elixir" value={elixir} brief={brief} />
      {dark_elixir !== null && !brief && <Amount of="dark_elixir" value={dark_elixir} />}
    </>
  );
}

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
