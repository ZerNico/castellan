// The device whose page is open.

import { useQuery } from "@tanstack/react-query";
import { useParams } from "@tanstack/react-router";
import { useEffect } from "react";
import type { Bot, Doing } from "./generated";
import { devicesOptions } from "./generated/@tanstack/react-query.gen";

let lastOpen: string | undefined;

/** The one in the address, otherwise the one that plays or the only one. With more, the user has
 * to choose, so the bot never starts on a phone that just happens to be connected. */
export function useDevice() {
  const params = useParams({ strict: false });
  const serial = params.serial ?? lastOpen;
  // Other pages keep the one that was open last.
  useEffect(() => {
    if (params.serial) lastOpen = params.serial;
  }, [params.serial]);
  // Devices come and go without the server noticing.
  const query = useQuery({ ...devicesOptions(), refetchInterval: 10_000 });
  const devices = query.data ?? [];
  const device = serial
    ? devices.find((d) => d.serial === serial)
    : (only(devices.filter((d) => d.bot.state !== "stopped")) ?? only(devices));
  return { device, devices, error: query.error, loading: query.isPending };
}

const only = <T>(list: T[]) => (list.length === 1 ? list[0] : undefined);

/** A short name: Wi-Fi debugging makes long ones. */
export function deviceName(serial: string): string {
  return /^adb-(.+?)-[^-]+\._adb-tls/.exec(serial)?.[1] ?? serial;
}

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
      return "Outside playing times";
    case "waiting":
      return "Trying again soon";
    case "playing":
      return bot.doing ? DOING[bot.doing] : "Playing";
  }
}
