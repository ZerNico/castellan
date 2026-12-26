// The header with the menu.

import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, type LinkProps, Outlet, useLocation, useMatches } from "@tanstack/react-router";
import { useEffect } from "react";
import { useDevice } from "./device";
import { onlineKey } from "./events";
import type { Device } from "./generated";
import { message, PROBLEM } from "./settings";
import { RemoveButton } from "./ui/controls";
import { NewVersion, Version } from "./ui/version";

export function Layout() {
  const { device, devices } = useDevice();
  const title = useMatches({ select: (matches) => matches.at(-1)?.staticData.title });
  useEffect(() => {
    document.title = title ? `${title} – Castellan` : "Castellan";
  }, [title]);
  const pathname = useLocation({ select: (location) => location.pathname });
  return (
    <div className="flex min-h-dvh flex-col">
      <header className="sticky top-0 z-20 bg-head text-head-fg shadow-sm">
        <div className="mx-auto flex h-14 max-w-6xl items-center gap-5 px-4 max-sm:gap-0 max-sm:px-2">
          <Link to="/" className="flex shrink-0 items-center gap-2.5 max-md:hidden">
            <img src="/icon.svg" alt="" className="size-8" />
            <span className="text-base font-semibold">Castellan</span>
          </Link>
          <nav className="flex min-w-0 flex-1 gap-1 max-sm:justify-between">
            <Tab
              // The start page shows a device, too.
              to={device && pathname !== "/" ? "/devices/$serial" : "/"}
              params={{ serial: device?.serial ?? "" }}
              exact
            >
              Live
            </Tab>
            <Tab to="/accounts">Accounts</Tab>
            <Tab to="/stats">Stats</Tab>
            <Tab to="/scripts">Scripts</Tab>
            <Tab to="/general">General</Tab>
          </nav>
          <NewVersion />
          <Playing devices={devices} />
        </div>
      </header>
      <Lost />
      <NotSaved />
      <main className="mx-auto w-full max-w-6xl flex-1 p-4">
        <h1 className="sr-only">{title}</h1>
        <Outlet />
      </main>
      <footer className="mx-auto w-full max-w-6xl px-4 pb-4">
        <Version />
      </footer>
    </div>
  );
}

/** How the bots are doing, on every page. */
function Playing({ devices }: { devices: Device[] }) {
  if (!devices.length) return null;
  const wrong = devices.filter(({ bot }) => bot.problem).length;
  const playing = devices.filter(({ bot }) => !["stopped", "paused"].includes(bot.state)).length;
  const text = wrong ? `${wrong} ${wrong === 1 ? "problem" : "problems"}` : `${playing} running`;
  return (
    <Link
      to="/accounts"
      className="flex shrink-0 items-center gap-2 text-head-muted max-sm:hidden hover:text-head-fg"
    >
      <span
        aria-hidden="true"
        className={`size-2 rounded-full ${wrong ? "bg-[#ee7a64]" : playing ? "bg-[#8fcb5c]" : "bg-head-muted/50"}`}
      />
      {text}
    </Link>
  );
}

/** Over the page, so nothing moves. */
function NotSaved() {
  const queries = useQueryClient();
  const { data: problem } = useQuery({ ...PROBLEM, enabled: false });
  if (!problem) return null;
  return (
    <div
      role="alert"
      className="fixed inset-x-4 bottom-4 z-30 mx-auto flex w-fit max-w-lg items-center gap-3 rounded-xl border border-danger/40 bg-card py-2 pr-2 pl-4 shadow-lg"
    >
      <span className="min-w-0 break-words text-danger">Not saved: {message(problem)}</span>
      <RemoveButton label="Close" onClick={() => queries.setQueryData(PROBLEM.queryKey, null)} />
    </div>
  );
}

/** Says that what's shown may be old. */
function Lost() {
  const { data: online } = useQuery({
    queryKey: onlineKey,
    queryFn: () => true,
    enabled: false,
  });
  if (online !== false) return null;
  return (
    <p
      role="status"
      className="fixed inset-x-0 bottom-0 z-30 animate-late bg-danger px-4 py-2 text-center font-semibold text-field"
    >
      Connection lost, trying again
    </p>
  );
}

function Tab({ exact = false, ...props }: LinkProps & { exact?: boolean }) {
  return (
    <Link
      activeOptions={{ exact }}
      className="flex h-9 items-center rounded-lg px-3.5 font-medium text-head-muted transition-colors max-sm:px-2.5 hover:text-head-fg aria-[current=page]:bg-white/12 aria-[current=page]:text-head-fg"
      {...props}
    />
  );
}
