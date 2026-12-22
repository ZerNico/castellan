// Keeps what was loaded up to date with what the server tells.

import type { QueryClient } from "@tanstack/react-query";
import type { Event } from "./generated";
import { attacksOptions, devicesOptions, logOptions } from "./generated/@tanstack/react-query.gen";

/** The server keeps this many, too. */
const LINES = 300;
const ATTACKS = 1000;

/** Until the returned function is called. */
export function listen(queries: QueryClient): () => void {
  const events = new EventSource("/api/events");
  // Also after the connection was lost, because something may have been missed.
  events.addEventListener("open", () => void queries.invalidateQueries());
  events.addEventListener("message", (message: MessageEvent<string>) => {
    apply(queries, JSON.parse(message.data) as Event);
  });
  return () => events.close();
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
      break;
    case "reload":
      void queries.invalidateQueries();
  }
}
