// What's upgraded in a village, and when it's done.

import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import type { Crew, Works } from "../generated";
import { worksOptions } from "../generated/@tanstack/react-query.gen";
import { Card } from "../ui/card";
import { Icon } from "../ui/icon";

/** `icon` is the game's name of where they are. */
const CREWS: Record<Crew, { name: string; icon: string }> = {
  builders: { name: "Builders", icon: "Builder's Hut" },
  laboratory: { name: "Laboratory", icon: "Laboratory" },
  pet_house: { name: "Pet House", icon: "Pet House" },
  builder_base: { name: "Builder Base", icon: "Builder Hall" },
  star_laboratory: { name: "Star Laboratory", icon: "Star Laboratory" },
};

/** The time, which goes on every half a minute. */
function useNow(): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(timer);
  }, []);
  return now;
}

/** Like the game writes it, but no seconds. */
function left(ms: number): string {
  const minutes = Math.max(1, Math.ceil(ms / 60_000));
  const [days, hours] = [Math.floor(minutes / 1440), Math.floor(minutes / 60) % 24];
  if (days) return `${days}d ${hours}h`;
  return hours ? `${hours}h ${minutes % 60}m` : `${minutes}m`;
}

/** Those that still run. */
const runningOf = ({ running }: Works, now: number) =>
  running.filter(({ done }) => done > now).toSorted((a, b) => a.done - b.done);

/** What every village has. */
const USUAL: Crew[] = ["builders", "laboratory"];
const HOME: Crew[] = [...USUAL, "pet_house"];

/** How many builders and laboratories are free, each with its picture. As long as the bot hasn't
 * looked, there's a dash. */
export function Crews({ account }: { account: string }) {
  const { data } = useQuery(worksOptions());
  const now = useNow();
  const all = data?.[account]?.filter(({ crew }) => HOME.includes(crew));
  if (!all?.length) {
    return USUAL.map((crew) => {
      const { name, icon } = CREWS[crew];
      return (
        <span key={crew} title={name} className="inline-flex items-center gap-1.5">
          <Icon name={icon} small />
          <span className="sr-only">{name}, not known yet</span>
          <span aria-hidden="true">–</span>
        </span>
      );
    });
  }
  return all.map((works) => {
    const running = runningOf(works, now);
    const free = works.all - running.length;
    const next = running[0];
    const { name, icon } = CREWS[works.crew];
    const title = `${name}: ${free} of ${works.all} free${next ? `, next in ${left(next.done - now)}` : ""}`;
    return (
      <span key={works.crew} title={title} className="inline-flex items-center gap-1.5">
        <Icon name={icon} small />
        <span className="sr-only">{title}</span>
        <span aria-hidden="true" className={free ? "text-accent-deep" : ""}>
          {free}/{works.all}
        </span>
      </span>
    );
  });
}

export function UpgradesCard({ account }: { account: string }) {
  const { data } = useQuery(worksOptions());
  const now = useNow();
  const all = data?.[account];
  if (!all?.length) return null;
  return (
    <Card title="Upgrades">
      <div className="grid gap-3">
        {all.map((works) => {
          const running = runningOf(works, now);
          return (
            <section key={works.crew}>
              <h3 className="flex items-center gap-2 text-muted">
                <Icon name={CREWS[works.crew].icon} small />
                {CREWS[works.crew].name}
                <span className="ml-auto">
                  {works.all - running.length}/{works.all} free
                </span>
              </h3>
              <ul>
                {running.map(({ name, done }, i) => (
                  <li key={`${name}-${i}`} className="flex min-h-9 items-center gap-2">
                    <Icon name={name === "Forge" ? "Capital Gold" : name} small />
                    <span className="min-w-0 flex-1 truncate">{name}</span>
                    <span className="shrink-0 font-semibold">{left(done - now)}</span>
                  </li>
                ))}
              </ul>
              {works.saving && <p>Saving for {works.saving}</p>}
            </section>
          );
        })}
      </div>
    </Card>
  );
}
