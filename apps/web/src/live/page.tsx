// What a device's bot does right now.

import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { botStatus, useDevice, useNames } from "../device";
import type { Device } from "../generated";
import { attacksOptions, logOptions } from "../generated/@tanstack/react-query.gen";
import { isToday, perHour, sum } from "../attacks/today";
import { Amount } from "../ui/amount";
import { buttonClass } from "../ui/button";
import { Card } from "../ui/card";
import { number } from "../ui/format";
import { Waiting } from "../ui/waiting";
import { message } from "../settings";
import { Video } from "./video";

export function LivePage() {
  const { device, devices, error, loading } = useDevice();
  if (!device && devices.length) return <Choice devices={devices} />;
  if (!device) {
    if (loading) return <Waiting />;
    if (error) return <p className="py-16 text-center text-muted">{message(error)}</p>;
    return (
      <div className="grid justify-items-center gap-3 py-16 text-center">
        <p className="text-muted">No device connected</p>
        <Link to="/devices" className={buttonClass("primary")}>
          Add a device
        </Link>
      </div>
    );
  }
  return (
    <div className="grid items-start gap-3 lg:grid-cols-[1fr_18rem]">
      <div className="grid min-w-0 gap-3">
        {device.bot.problem && (
          <p role="alert" className="rounded-xl border border-danger/40 bg-card p-3.5 text-danger">
            {device.bot.problem}
          </p>
        )}
        <Video key={device.serial} serial={device.serial} disabled={!device.ready} />
        <div className="lg:hidden">
          <Today serial={device.serial} />
        </div>
        <Log serial={device.serial} />
      </div>
      <div className="max-lg:hidden">
        <Today serial={device.serial} />
      </div>
    </div>
  );
}

function Choice({ devices }: { devices: Device[] }) {
  const nameOf = useNames();
  return (
    <Card title="Devices">
      <ul>
        {devices.map(({ serial, ready, status, bot }) => (
          <li key={serial}>
            <Link
              to="/devices/$serial"
              params={{ serial }}
              className="-mx-2 flex min-h-11 items-center justify-between gap-4 rounded-lg px-2 hover:bg-tint"
            >
              <span className="truncate font-semibold">{nameOf(serial)}</span>
              <span className="shrink-0 text-muted">{ready ? botStatus(bot) : status}</span>
            </Link>
          </li>
        ))}
      </ul>
    </Card>
  );
}

function Today({ serial }: { serial: string }) {
  const { data } = useQuery(attacksOptions());
  const attacks =
    data?.filter(
      ({ at, village, serial: on }) => on === serial && village === "home" && isToday(at),
    ) ?? [];
  const { gold, elixir, dark_elixir } = sum(attacks);
  const last = attacks[0];
  const hourly = perHour(attacks);
  return (
    <Card title="Today">
      <div className="grid gap-1 text-lg font-semibold">
        <Amount of="gold" value={gold} />
        <Amount of="elixir" value={elixir} />
        {dark_elixir !== null && <Amount of="dark_elixir" value={dark_elixir} />}
      </div>
      <dl className="mt-3 grid grid-cols-[1fr_auto] gap-y-1.5 *:even:text-right *:even:font-semibold">
        <dt className="text-muted">Attacks</dt>
        <dd>{attacks.length}</dd>
        <dt className="text-muted">Gold and elixir per hour</dt>
        <dd>{hourly === null ? "–" : number(hourly)}</dd>
        <dt className="text-muted">Last damage</dt>
        <dd>{last ? `${last.damage}%` : "–"}</dd>
      </dl>
    </Card>
  );
}

const clock = new Intl.DateTimeFormat("en-GB", { timeStyle: "medium" });

function Log({ serial }: { serial: string }) {
  const { data } = useQuery(logOptions({ path: { serial } }));
  return (
    <Card title="Log">
      {data?.length ? (
        <ol className="max-h-96 overflow-y-auto">
          {data.toReversed().map((line, i) => (
            // Lines have no name of their own, and only come and go at the ends.
            <li key={`${line.at}-${data.length - i}`} className="flex gap-3 py-0.5">
              <time className="text-muted">{clock.format(line.at)}</time>
              <span className="min-w-0 break-words">{line.text}</span>
            </li>
          ))}
        </ol>
      ) : (
        <p className="text-muted">Nothing yet</p>
      )}
    </Card>
  );
}
