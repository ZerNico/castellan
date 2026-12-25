// Keeps what was loaded up to date with what the server tells.

import type { QueryClient } from "@tanstack/react-query";
import type { Event } from "./generated";
import {
  attacksOptions,
  daysOptions,
  devicesOptions,
  logOptions,
  settingsOptions,
  worksOptions,
} from "./generated/@tanstack/react-query.gen";
import { unitsKey } from "./live/units";
import { SAVING } from "./settings";

/** Whether the server tells what changes. `false` while the connection is lost. */
export const onlineKey = ["online"];

/** The server keeps this many, too. */
const LINES = 300;
/** How long to wait before connecting again, in ms. */
const AGAIN = 3000;
const ATTACKS = 1000;

/**
 * Until the returned function is called. Only while the page is visible: browsers allow six
 * connections to a server, and hidden tabs would use them up.
 */
export function listen(queries: QueryClient): () => void {
  let events: EventSource | null = null;
  let again: ReturnType<typeof setTimeout> | undefined;
  const close = () => {
    events?.close();
    events = null;
  };
  const connect = () => {
    if (document.hidden) return close();
    if (events) return;
    events = new EventSource("/api/events");
    // Also after it was away or lost, because something may have been missed.
    events.addEventListener("open", () => {
      queries.setQueryData(onlineKey, true);
      void queries.invalidateQueries({ predicate: ({ queryKey }) => queryKey !== onlineKey });
    });
    // The browser connects again by itself, but gives up on some answers.
    events.addEventListener("error", () => {
      queries.setQueryData(onlineKey, false);
      if (events?.readyState !== EventSource.CLOSED) return;
      close();
      clearTimeout(again);
      again = setTimeout(connect, AGAIN);
    });
    events.addEventListener("message", (message: MessageEvent<string>) => {
      apply(queries, JSON.parse(message.data) as Event);
    });
  };
  connect();
  document.addEventListener("visibilitychange", connect);
  window.addEventListener("pagehide", close);
  window.addEventListener("pageshow", connect);
  return () => {
    document.removeEventListener("visibilitychange", connect);
    window.removeEventListener("pagehide", close);
    window.removeEventListener("pageshow", connect);
    clearTimeout(again);
    close();
  };
}

function apply(queries: QueryClient, event: Event) {
  switch (event.type) {
    case "bot": {
      const { serial, bot } = event;
      queries.setQueryData(devicesOptions().queryKey, (devices) =>
        devices?.map((device) => (device.serial === serial ? { ...device, bot } : device)),
      );
      break;
    }
    case "log": {
      const { serial, line } = event;
      queries.setQueryData(
        logOptions({ path: { serial } }).queryKey,
        (lines) => lines && [...lines, line].slice(-LINES),
      );
      break;
    }
    case "attack":
      queries.setQueryData(
        attacksOptions().queryKey,
        (attacks) => attacks && [event.attack, ...attacks].slice(0, ATTACKS),
      );
      void queries.invalidateQueries({ queryKey: daysOptions().queryKey });
      break;
    case "units":
      queries.setQueryData(unitsKey(event.serial), event.units);
      break;
    case "works":
      void queries.invalidateQueries({ queryKey: worksOptions().queryKey });
      break;
    case "settings":
      // Our own changes come back with their answer, and later ones are already shown.
      if (!queries.isMutating({ mutationKey: SAVING })) {
        void queries.invalidateQueries({ queryKey: settingsOptions().queryKey });
      }
      break;
    case "limit":
    case "trouble":
      // It is in the log, too.
      break;
    case "reload":
      void queries.invalidateQueries();
  }
}
