// All attacks: today's loot, the last ones as bars, and a list.

import { useQuery } from "@tanstack/react-query";
import { useDevice, useNames } from "../device";
import type { Attack } from "../generated";
import { attacksOptions } from "../generated/@tanstack/react-query.gen";
import { AccountName } from "../ui/account";
import { Amount } from "../ui/amount";
import { Card } from "../ui/card";
import { number } from "../ui/format";
import { Waiting } from "../ui/waiting";
import { isToday, perHour, sum } from "./today";

/** How many the bars and the list show. */
const BARS = 24;
const ROWS = 100;

const time = new Intl.DateTimeFormat("en-GB", { timeStyle: "short" });
const day = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short" });
const when = (at: number) =>
  isToday(at) ? time.format(at) : `${day.format(at)} ${time.format(at)}`;

export function AttacksPage() {
  const { data: attacks } = useQuery(attacksOptions());
  const { devices } = useDevice();
  const nameOf = useNames();
  if (!attacks) return <Waiting />;
  if (!attacks.length) return <p className="py-16 text-center text-muted">No attacks yet</p>;
  // The Builder Base has gold of its own, so it's only counted.
  const home = attacks.filter(({ village }) => village === "home");
  const today = home.filter(({ at }) => isToday(at));
  const builder = attacks.filter(({ at, village }) => village === "builder" && isToday(at));
  const { gold, elixir, dark_elixir } = sum(today);
  const hourly = perHour(today);
  const damage = today.reduce((all, attack) => all + attack.damage, 0) / today.length;
  return (
    <div className="grid gap-3">
      <div className="grid gap-3 lg:grid-cols-[18rem_1fr]">
        <Card title="Today">
          <div className="grid gap-1 text-lg font-semibold">
            <Amount of="gold" value={gold} />
            <Amount of="elixir" value={elixir} />
            {dark_elixir !== null && <Amount of="dark_elixir" value={dark_elixir} />}
          </div>
          <dl className="mt-3 grid grid-cols-[1fr_auto] gap-y-1.5 *:even:text-right *:even:font-semibold">
            <dt className="text-muted">Attacks</dt>
            <dd>{today.length}</dd>
            <dt className="text-muted">Gold and elixir per hour</dt>
            <dd>{hourly === null ? "–" : number(hourly)}</dd>
            <dt className="text-muted">Damage on average</dt>
            <dd>{today.length ? `${Math.round(damage)}%` : "–"}</dd>
            {builder.length > 0 && (
              <>
                <dt className="text-muted">Builder Base</dt>
                <dd>{builder.length}</dd>
              </>
            )}
          </dl>
        </Card>
        <Card title="Loot per attack">
          <Bars attacks={home.slice(0, BARS).toReversed()} />
        </Card>
      </div>
      <ol className="overflow-hidden rounded-xl border border-line bg-card">
        {attacks.slice(0, ROWS).map((attack) => (
          <Row
            key={`${attack.serial}-${attack.at}`}
            attack={attack}
            device={devices.length > 1 ? nameOf(attack.serial) : null}
          />
        ))}
      </ol>
    </div>
  );
}

function Row({ attack, device }: { attack: Attack; device: string | null }) {
  const { at, village, account, gained, damage, seconds } = attack;
  return (
    <li className="flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-line px-3.5 py-2.5 sm:gap-x-5 first:border-0">
      <time className="text-muted sm:w-24">{when(at)}</time>
      <span className="flex flex-1 flex-wrap gap-x-5 gap-y-1 max-sm:order-1 max-sm:basis-full">
        <Amount of="gold" value={gained.gold} />
        {village === "home" ? (
          <Amount of="elixir" value={gained.elixir} />
        ) : (
          <span className="text-muted">Builder Base</span>
        )}
        {gained.dark_elixir !== null && <Amount of="dark_elixir" value={gained.dark_elixir} />}
      </span>
      {account ? <AccountName id={account} /> : <span className="text-muted">{device}</span>}
      <span className="ml-auto text-right sm:w-24">
        <span className="font-semibold">{damage}%</span>
        <span className="text-muted"> {seconds} s</span>
      </span>
    </li>
  );
}

/** Gold below elixir. The numbers are in the list, too. */
function Bars({ attacks }: { attacks: Attack[] }) {
  const all = attacks.map(({ gained }) => gained.gold + gained.elixir);
  const most = Math.max(1, ...all);
  return (
    <>
      <div className="flex h-32 items-end gap-1 border-b border-line" aria-hidden="true">
        {attacks.map(({ at, gained: { gold, elixir } }) => (
          <div
            key={at}
            title={`${when(at)}: ${number(gold)} gold, ${number(elixir)} elixir`}
            className="flex h-full max-w-8 flex-1 flex-col justify-end gap-0.5 hover:opacity-75"
          >
            <span className="rounded-t bg-elixir" style={{ height: `${(elixir / most) * 97}%` }} />
            <span className="bg-gold" style={{ height: `${(gold / most) * 97}%` }} />
          </div>
        ))}
      </div>
      <p className="mt-2 flex gap-4 text-muted">
        <span className="inline-flex items-center gap-1.5">
          <span className="size-2.5 rounded-full bg-gold" /> Gold
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="size-2.5 rounded-full bg-elixir" /> Elixir
        </span>
        <span className="ml-auto">Highest {number(most)}</span>
      </p>
    </>
  );
}
