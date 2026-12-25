// Which device the page is about, what its bot does, and Start or Stop.

import { Link } from "@tanstack/react-router";
import { useNames } from "../device";
import { PauseButton, PlayButton } from "../devices/play-button";
import { Status } from "../devices/status";
import type { Device } from "../generated";
import { AccountName } from "../ui/account";
import { Amount } from "../ui/amount";

/** Also if it's further to the side than a phone is wide. */
const show = (tab: HTMLAnchorElement | null) =>
  tab?.scrollIntoView({ block: "nearest", inline: "nearest" });

export function Head({ device, devices }: { device: Device; devices: Device[] }) {
  const nameOf = useNames();
  const { serial, bot } = device;
  return (
    <div className="mb-3 grid grid-cols-[minmax(0,1fr)] gap-3">
      {devices.length > 1 && (
        <nav aria-label="Devices" className="flex gap-2 overflow-x-auto">
          {devices.map((one) => (
            <Link
              key={one.serial}
              ref={one === device ? show : undefined}
              to="/devices/$serial"
              params={{ serial: one.serial }}
              aria-current={one === device ? "page" : undefined}
              className="flex h-9 shrink-0 items-center gap-2 rounded-lg border border-line px-3 text-muted hover:bg-card aria-[current=page]:border-accent aria-[current=page]:bg-card aria-[current=page]:font-semibold aria-[current=page]:text-fg"
            >
              <span
                aria-hidden="true"
                className={`size-2 rounded-full ${one.bot.problem ? "bg-danger" : ["stopped", "paused"].includes(one.bot.state) ? "bg-off" : "bg-accent"}`}
              />
              {nameOf(one.serial)}
            </Link>
          ))}
        </nav>
      )}
      <div className="flex min-h-12 items-center gap-x-4 gap-y-2 max-sm:flex-wrap">
        <div className="min-w-0 flex-1">
          <div className="flex h-7 min-w-0 items-center text-lg font-semibold">
            {bot.account ? (
              <AccountName id={bot.account} />
            ) : (
              <span className="truncate">{nameOf(serial)}</span>
            )}
          </div>
          <Status device={device} />
        </div>
        {/* On phones a line of its own, which stays while it's empty so nothing moves. */}
        <div className="flex h-5 shrink-0 gap-4 max-sm:order-last max-sm:w-full">
          {bot.stored && (
            <>
              <Amount of="gold" value={bot.stored.gold} />
              <Amount of="elixir" value={bot.stored.elixir} />
              {bot.stored.dark_elixir !== null && (
                <Amount of="dark_elixir" value={bot.stored.dark_elixir} />
              )}
            </>
          )}
        </div>
        <div className="flex shrink-0 gap-2">
          <PauseButton device={device} />
          <PlayButton device={device} />
        </div>
      </div>
    </div>
  );
}
