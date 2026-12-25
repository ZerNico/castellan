// The device whose page is open.

import { useQuery } from "@tanstack/react-query";
import { useParams } from "@tanstack/react-router";
import { useEffect, useSyncExternalStore } from "react";
import type { Bot, Device, Doing, Settings } from "./generated";
import { devicesOptions, settingsOptions } from "./generated/@tanstack/react-query.gen";

/** The one that was open last, also after a reload. Without storage it's only known until
 * then. */
const LAST = "device";
let last: string | undefined;
try {
  last = localStorage.getItem(LAST) ?? undefined;
} catch {}
const listeners = new Set<() => void>();
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => listeners.delete(listener);
};

/** Makes a device the one that all pages are about. */
export function chooseDevice(serial: string) {
  if (serial === last) return;
  last = serial;
  try {
    localStorage.setItem(LAST, serial);
  } catch {}
  for (const listener of listeners) listener();
}

/** The one in the address, otherwise the one that plays or the only one. With more, the user has
 * to choose, so the bot never starts on a phone that just happens to be connected. */
export function useDevice() {
  const params = useParams({ strict: false });
  const known = useSyncExternalStore(subscribe, () => last);
  const serial = params.serial ?? known;
  // Other pages keep the one that was open last.
  useEffect(() => {
    if (params.serial) chooseDevice(params.serial);
  }, [params.serial]);
  // Devices come and go without the server noticing.
  const query = useQuery({ ...devicesOptions(), refetchInterval: 10_000 });
  const { data: settings, error, isPending } = useQuery(settingsOptions());
  const all = query.data ?? [];
  // Whatever else is connected is only offered when adding one.
  const devices = all.filter(
    ({ serial: one, bot }) => settings?.devices[one] || bot.state !== "stopped",
  );
  const chosen = all.find((d) => d.serial === serial && (params.serial || devices.includes(d)));
  const running = only(devices.filter((d) => d.bot.state !== "stopped"));
  const device = params.serial ? chosen : (chosen ?? running ?? only(devices));
  return {
    device,
    devices,
    all,
    error: query.error ?? error,
    loading: query.isPending || isPending,
  };
}

const only = <T>(list: T[]) => (list.length === 1 ? list[0] : undefined);

const modelOf = (device: Device | undefined) =>
  device?.model?.startsWith("redroid") ? "Android container" : device?.model;

/** What the user calls a device, or its model, or its address if it's gone. */
function nameOf(serial: string, settings: Settings | undefined, devices: Device[]): string {
  const own = settings?.devices[serial]?.name;
  if (own) return own;
  const name = modelOf(devices.find((device) => device.serial === serial));
  // Wi-Fi debugging makes long ones.
  const address = /^adb-(.+?)-[^-]+\._adb-tls/.exec(serial)?.[1] ?? serial;
  if (!name) return address;
  const others = devices.filter((device) => modelOf(device) === name);
  return others.length > 1 ? `${name} (${address})` : name;
}

export function useNames(): (serial: string) => string {
  const { data: settings } = useQuery(settingsOptions());
  const { data: devices = [] } = useQuery(devicesOptions());
  return (serial) => nameOf(serial, settings, devices);
}

const time = new Intl.DateTimeFormat("en-GB", { timeStyle: "short" });

const DOING: Record<Doing, string> = {
  collecting: "Collecting",
  upgrading: "Upgrading",
  clearing: "Removing obstacles",
  donating: "Donating troops",
  searching: "Searching",
  attacking: "Attacking",
  raiding: "Raiding",
  challenges: "Clan Games",
  capital: "Clan Capital",
  helpers: "Sending helpers",
  switching: "Switching accounts",
  resting: "Idle",
};

export function botStatus(bot: Bot): string {
  if (bot.pausing && bot.state !== "paused") {
    return bot.doing === "attacking" ? "Pausing after this attack" : "Pausing";
  }
  switch (bot.state) {
    case "stopped":
      return "Stopped";
    case "starting":
      return "Starting";
    case "looking":
      return "Finding accounts";
    case "resting":
      return bot.until === null ? "Away" : `Away until ${time.format(bot.until)}`;
    case "paused":
      return "Paused";
    case "waiting":
      return "Waiting";
    case "playing":
      return (
        (bot.doing ? DOING[bot.doing] : "Playing") +
        (bot.village === "builder" ? ", Builder Base" : "")
      );
  }
}

/** Whether a bot can start on it. One that's off may be an emulator the bot starts itself. */
export const canStart = ({ ready, status }: Pick<Device, "ready" | "status">) =>
  ready || status === "gone";

/** adb's words for devices that can't be used. */
const STATUS: Record<string, string> = {
  offline: "Doesn't answer",
  unauthorized: "Allow USB debugging on the device",
  gone: "Not connected",
};

/** What its bot does, or why it can't be played. */
export function deviceStatus({ ready, status, bot }: Pick<Device, "ready" | "status" | "bot">) {
  return ready || bot.state !== "stopped" ? botStatus(bot) : (STATUS[status] ?? status);
}
