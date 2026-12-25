// What a device's bot does right now.

import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { deviceStatus, useDevice, useNames } from "../device";
import type { Device } from "../generated";
import { attacksOptions, logOptions } from "../generated/@tanstack/react-query.gen";
import { Today } from "../attacks/today-card";
import { useAccounts } from "../ui/account";
import { Button, buttonClass } from "../ui/button";
import { Card } from "../ui/card";
import { saveFile } from "../ui/file";
import { Waiting } from "../ui/waiting";
import { Head } from "./head";
import { Video } from "./video";
import { useLast } from "../ui/remember";
import { UpgradesCard } from "./works";

export function LivePage() {
  const { device, devices, error, loading } = useDevice();
  if (!device && devices.length) return <Choice devices={devices} />;
  if (!device) {
    if (loading || error) return <Waiting error={error} />;
    return (
      <div className="grid justify-items-center gap-3 py-16 text-center">
        <p className="text-muted">No device yet</p>
        <Link to="/accounts" search={{ add: true }} className={buttonClass("primary")}>
          Add a device
        </Link>
      </div>
    );
  }
  const { serial } = device;
  return (
    <>
      <Head device={device} devices={devices} />
      <div className="grid items-start gap-3 lg:grid-cols-[1fr_18rem]">
        <div className="grid min-w-0 gap-3">
          <Video key={serial} serial={serial} disabled={!device.ready} />
          <div className="lg:hidden">
            <DeviceToday serial={serial} />
          </div>
          <Log serial={serial} />
        </div>
        <div className="grid gap-3">
          <div className="max-lg:hidden">
            <DeviceToday serial={serial} />
          </div>
          <Works key={serial} device={device} />
        </div>
      </div>
    </>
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
              <span className="shrink-0 text-muted">{deviceStatus({ ready, status, bot })}</span>
            </Link>
          </li>
        ))}
      </ul>
    </Card>
  );
}

function Works({ device }: { device: Device }) {
  const accounts = useAccounts().filter(
    ({ serial, account }) => serial === device.serial && account.on,
  );
  // While it switches it's still the last one's, and before anyone played the first one's.
  const last = useLast(
    `account ${device.serial}`,
    device.bot.account,
    accounts[0]?.account.id ?? null,
  );
  const account = accounts.find((one) => one.account.id === last)?.account.id;
  return account ? <UpgradesCard account={account} /> : null;
}

function DeviceToday({ serial }: { serial: string }) {
  const { data } = useQuery(attacksOptions());
  return <Today attacks={data?.filter((attack) => attack.serial === serial) ?? []} />;
}

const clock = new Intl.DateTimeFormat("en-GB", { timeStyle: "medium" });

function Log({ serial }: { serial: string }) {
  const { data } = useQuery(logOptions({ path: { serial } }));
  const text = () => data?.map(({ at, text: what }) => `${clock.format(at)} ${what}`).join("\n");
  return (
    <Card>
      <div className="mb-2 flex min-h-9 items-center justify-between gap-3">
        <h2 className="font-semibold">Log</h2>
        {!!data?.length && (
          <Button onClick={() => saveFile("castellan-log.txt", text() ?? "")}>Save</Button>
        )}
      </div>
      {data?.length ? (
        <ol className="h-80 overflow-y-auto">
          {data.toReversed().map((line, i) => (
            // Lines have no name of their own, and only come and go at the ends.
            <li key={`${line.at}-${data.length - i}`} className="flex gap-3 py-0.5">
              <time className="text-muted">{clock.format(line.at)}</time>
              <span className="min-w-0 break-words">{line.text}</span>
            </li>
          ))}
        </ol>
      ) : (
        <p className="h-80 text-muted">Nothing yet</p>
      )}
    </Card>
  );
}
