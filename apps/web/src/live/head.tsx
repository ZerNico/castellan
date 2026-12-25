// Which device the page is about, what its bot does, and Start or Stop.

import { Link } from "@tanstack/react-router";
import { useNames } from "../device";
import { HideButton } from "../devices/hide-button";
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
    <>
      {devices.length > 1 && (
        <nav aria-label="Devices" className="mb-1 flex gap-2 overflow-x-auto">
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
      {/* Stays under the menu, so the bot can be stopped from anywhere. What scrolls below fades. */}
      <div className="z-10 -mx-4 mb-1 flex min-h-16 items-center gap-x-4 gap-y-2 bg-page px-4 py-2 after:pointer-events-none after:absolute after:inset-x-0 after:top-full after:h-3 after:bg-linear-to-b after:from-page after:to-transparent max-sm:flex-wrap [@media(min-height:35rem)]:sticky [@media(min-height:35rem)]:top-14 [@media(max-height:35rem)]:relative">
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
              <Amount
                of={bot.village === "builder" ? "builder_gold" : "gold"}
                value={bot.stored.gold}
              />
              <Amount
                of={bot.village === "builder" ? "builder_elixir" : "elixir"}
                value={bot.stored.elixir}
              />
              {bot.stored.dark_elixir !== null && (
                <Amount of="dark_elixir" value={bot.stored.dark_elixir} />
              )}
            </>
          )}
        </div>
        <div className="flex shrink-0 gap-2">
          <HideButton serial={serial} />
          <PauseButton device={device} />
          <PlayButton device={device} />
        </div>
      </div>
    </>
  );
}
