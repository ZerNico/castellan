// What a device's bot does right now.

import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { deviceStatus, useDevice, useNames } from "../device";
import type { Device } from "../generated";
import { attacksOptions, logOptions } from "../generated/@tanstack/react-query.gen";
import { Today } from "../attacks/today-card";
import { Button, buttonClass } from "../ui/button";
import { Card } from "../ui/card";
import { saveFile } from "../ui/file";
import { Waiting } from "../ui/waiting";
import { Video } from "./video";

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
          <DeviceToday serial={device.serial} />
        </div>
        <Log serial={device.serial} />
      </div>
      <div className="max-lg:hidden">
        <DeviceToday serial={device.serial} />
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
              <span className="shrink-0 text-muted">{deviceStatus({ ready, status, bot })}</span>
            </Link>
          </li>
        ))}
      </ul>
    </Card>
  );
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
