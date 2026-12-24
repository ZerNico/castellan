// The device whose page is open.

import { useQuery } from "@tanstack/react-query";
import { useParams } from "@tanstack/react-router";
import { useEffect } from "react";
import type { Bot, Doing, Settings } from "./generated";
import { devicesOptions, settingsOptions } from "./generated/@tanstack/react-query.gen";

/** Also after a reload. Without storage it's only known until then. */
const LAST = "device";
let lastOpen: string | undefined;
try {
  lastOpen = localStorage.getItem(LAST) ?? undefined;
} catch {}

/** The one in the address, otherwise the one that plays or the only one. With more, the user has
 * to choose, so the bot never starts on a phone that just happens to be connected. */
export function useDevice() {
  const params = useParams({ strict: false });
  const serial = params.serial ?? lastOpen;
  // Other pages keep the one that was open last.
  useEffect(() => {
    if (!params.serial) return;
    lastOpen = params.serial;
    try {
      localStorage.setItem(LAST, params.serial);
    } catch {}
  }, [params.serial]);
  // Devices come and go without the server noticing.
  const query = useQuery({ ...devicesOptions(), refetchInterval: 10_000 });
  const devices = query.data ?? [];
  const chosen = devices.find((d) => d.serial === serial);
  const running = only(devices.filter((d) => d.bot.state !== "stopped"));
  const device = params.serial ? chosen : (chosen ?? running ?? only(devices));
  return { device, devices, error: query.error, loading: query.isPending };
}

const only = <T>(list: T[]) => (list.length === 1 ? list[0] : undefined);

/** What the user calls a device, or its serial, which is long with Wi-Fi debugging. */
export function nameOf(serial: string, settings: Settings | undefined): string {
  const short = /^adb-(.+?)-[^-]+\._adb-tls/.exec(serial)?.[1] ?? serial;
  return settings?.devices[serial]?.name ?? short;
}

export function useNames(): (serial: string) => string {
  const { data } = useQuery(settingsOptions());
  return (serial) => nameOf(serial, data);
}

const time = new Intl.DateTimeFormat("en-GB", { timeStyle: "short" });

const DOING: Record<Doing, string> = {
  collecting: "Collecting",
  upgrading: "Upgrading",
  clearing: "Removing obstacles",
  searching: "Searching",
  attacking: "Attacking",
  switching: "Switching accounts",
  resting: "Resting at home",
};

export function botStatus(bot: Bot): string {
  switch (bot.state) {
    case "stopped":
      return "Stopped";
    case "starting":
      return "Starting";
    case "looking":
      return "Looking up accounts";
    case "resting":
      return bot.until === null ? "Resting" : `Resting until ${time.format(bot.until)}`;
    case "waiting":
      return "Waiting";
    case "playing":
      return bot.doing ? DOING[bot.doing] : "Playing";
  }
}
