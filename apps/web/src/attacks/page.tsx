// All attacks: today's loot, bars for days or single attacks, and a list.

import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useNames } from "../device";
import type { Attack, Day } from "../generated";
import { attacksOptions, daysOptions } from "../generated/@tanstack/react-query.gen";
import { useSettings } from "../settings";
import { AccountName } from "../ui/account";
import { Amount } from "../ui/amount";
import { Card } from "../ui/card";
import { Choice, Segments } from "../ui/controls";
import { Waiting } from "../ui/waiting";
import { type Bar, Bars } from "./bars";
import { isToday } from "./today";
import { Today } from "./today-card";

/** How many the bars and the list show. */
const DAYS = 14;
const BARS = 24;
const ROWS = 100;

const time = new Intl.DateTimeFormat("en-GB", { timeStyle: "short" });
const day = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short" });
const when = (at: number) =>
  isToday(at) ? time.format(at) : `${day.format(at)} ${time.format(at)}`;

/** Tells villages apart, by their device and account. */
const villageOf = ({ serial, account }: Pick<Attack, "serial" | "account">) =>
  JSON.stringify([serial, account]);
const ALL = "";

export function AttacksPage() {
  const { data: attacks, error } = useQuery(attacksOptions());
  const { data: days } = useQuery(daysOptions());
  const { settings } = useSettings();
  const nameOf = useNames();
  const [chosen, setChosen] = useState(ALL);
  if (!attacks || !days) return <Waiting error={error} />;
  if (!attacks.length) return <p className="py-16 text-center text-muted">No attacks yet</p>;

  const villages = new Map([...days, ...attacks].map((one) => [villageOf(one), one]));
  const label = ({ serial, account }: Pick<Attack, "serial" | "account">) => {
    const place = settings?.devices[serial]?.accounts.findIndex(({ id }) => id === account) ?? -1;
    if (account === null) return nameOf(serial);
    return `${nameOf(serial)}, ${place < 0 ? "removed account" : `account ${place + 1}`}`;
  };
  const wanted = (one: Pick<Attack, "serial" | "account">) =>
    chosen === ALL || villageOf(one) === chosen;
  const shown = attacks.filter(wanted);
  return (
    <div className="grid gap-3">
      {villages.size > 1 && (
        <div>
          <Choice
            label="Village"
            value={chosen}
            options={[
              { value: ALL, label: "All villages" },
              ...[...villages].map(([value, one]) => ({ value, label: label(one) })),
            ]}
            onChange={setChosen}
          />
        </div>
      )}
      <div className="grid gap-3 lg:grid-cols-[18rem_1fr]">
        <Today attacks={shown} />
        <Loot attacks={shown} days={days.filter(wanted)} />
      </div>
      <ol className="overflow-hidden rounded-xl border border-line bg-card">
        {shown.slice(0, ROWS).map((attack) => (
          <Row
            key={`${attack.serial}-${attack.at}`}
            attack={attack}
            device={villages.size > 1 ? nameOf(attack.serial) : null}
          />
        ))}
      </ol>
    </div>
  );
}

const PER = [
  { value: "day", label: "Days" },
  { value: "attack", label: "Attacks" },
];

function Loot({ attacks, days }: { attacks: Attack[]; days: Day[] }) {
  const [per, setPer] = useState("day");
  const single = attacks
    .filter(({ village }) => village === "home")
    .slice(0, BARS)
    .toReversed()
    .map(({ serial, at, gained }) => ({ key: `${serial}-${at}`, title: when(at), ...gained }));
  return (
    <Card>
      <div className="mb-3 flex items-center justify-between gap-3">
        <h2 className="font-semibold">Loot</h2>
        <Segments label="Loot per" value={per} options={PER} onChange={setPer} />
      </div>
      <Bars bars={per === "day" ? perDay(days) : single} />
    </Card>
  );
}

/** All villages of a day together, and days without attacks, too. */
function perDay(days: Day[]): Bar[] {
  return Array.from({ length: DAYS }, (_, i) => {
    const date = new Date();
    date.setDate(date.getDate() - (DAYS - 1 - i));
    const key = date.toLocaleDateString("sv-SE");
    const those = days.filter((one) => one.date === key);
    const total = (of: "gold" | "elixir") => those.reduce((all, one) => all + one.gained[of], 0);
    const count = those.reduce((all, one) => all + one.attacks, 0);
    const title = `${day.format(date)}, ${count} ${count === 1 ? "attack" : "attacks"}`;
    return { key, title, gold: total("gold"), elixir: total("elixir") };
  });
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
