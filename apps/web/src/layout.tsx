// The header with the menu.

import { useQuery } from "@tanstack/react-query";
import { Link, type LinkProps, Outlet, useLocation, useMatches } from "@tanstack/react-router";
import { useEffect } from "react";
import { useDevice } from "./device";
import { onlineKey } from "./events";
import { Version } from "./ui/version";

export function Layout() {
  const { device } = useDevice();
  const title = useMatches({ select: (matches) => matches.at(-1)?.staticData.title });
  useEffect(() => {
    document.title = title ? `${title} – Castellan` : "Castellan";
  }, [title]);
  const pathname = useLocation({ select: (location) => location.pathname });
  return (
    <div className="flex min-h-dvh flex-col">
      <header className="bg-head text-head-fg">
        <div className="mx-auto flex max-w-6xl items-end gap-3 px-4 pt-2.5">
          <Link to="/" aria-label="Castellan" className="mb-2 shrink-0 max-sm:hidden">
            <img src="/icon.svg" alt="" className="-ml-1 size-8" />
          </Link>
          <nav className="flex min-w-0 gap-1">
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
        </div>
      </header>
      <Lost />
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
      className="rounded-t-lg px-3.5 py-2.5 text-head-muted max-sm:px-2.5 hover:text-head-fg aria-[current=page]:bg-page aria-[current=page]:font-semibold aria-[current=page]:text-fg"
      {...props}
    />
  );
}
