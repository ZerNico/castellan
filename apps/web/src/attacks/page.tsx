// All attacks: today's loot, bars for days or single attacks, and a list.

import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { ChartColumnIcon } from "lucide-react";
import { useState } from "react";
import type { Attack, Day } from "../generated";
import { attacksOptions, daysOptions } from "../generated/@tanstack/react-query.gen";
import { AccountName, useAccountLabel } from "../ui/account";
import { Amount } from "../ui/amount";
import { Button, buttonClass } from "../ui/button";
import { Card } from "../ui/card";
import { Choice, Segments } from "../ui/controls";
import { Empty } from "../ui/empty";
import { Waiting } from "../ui/waiting";
import { type Bar, Bars } from "./bars";
import { isToday } from "./today";
import { Today } from "./today-card";

/** How many the bars and the list show. */
const DAYS = 14;
const BARS = 24;
const ROWS = 20;

const time = new Intl.DateTimeFormat("en-GB", { timeStyle: "short" });
const day = new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short" });
const when = (at: number) =>
  isToday(at) ? time.format(at) : `${day.format(at)} ${time.format(at)}`;

const ALL = "";

export function AttacksPage() {
  const { data: attacks, error } = useQuery(attacksOptions());
  const { data: days } = useQuery(daysOptions());
  const labelOf = useAccountLabel();
  const [chosen, setChosen] = useState(ALL);
  const [rows, setRows] = useState(ROWS);
  if (!attacks || !days) return <Waiting error={error} />;
  if (!attacks.length) {
    return (
      <Empty
        picture={<ChartColumnIcon />}
        title="No attacks yet"
        about="Loot and damage of every attack will be here"
      >
        <Link to="/" className={buttonClass("primary")}>
          Go to Live
        </Link>
      </Empty>
    );
  }

  const villages = [...new Set([...days, ...attacks].flatMap(({ account }) => account ?? []))];
  const wanted = (one: Pick<Attack, "account">) => chosen === ALL || one.account === chosen;
  const shown = attacks.filter(wanted);
  return (
    <div className="grid gap-3">
      {villages.length > 1 && (
        <div>
          <Choice
            label="Village"
            value={chosen}
            options={[
              { value: ALL, label: "All villages" },
              ...villages.map((id) => ({
                value: id,
                label: labelOf(id),
                node: <AccountName id={id} />,
              })),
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
        {shown.slice(0, rows).map((attack) => (
          <Row key={`${attack.serial}-${attack.at}`} attack={attack} named={villages.length > 1} />
        ))}
      </ol>
      {shown.length > rows && (
        <div>
          <Button onClick={() => setRows(rows + 5 * ROWS)}>Show more</Button>
        </div>
      )}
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
    .map(({ serial, at, gained, damage }) => ({
      key: `${serial}-${at}`,
      short: when(at),
      title: `${when(at)}, ${damage}%`,
      gold: gained.gold,
      elixir: gained.elixir,
      dark: gained.dark_elixir ?? 0,
    }));
  return (
    <Card>
      <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
        <h2 className="font-semibold max-sm:sr-only">Loot</h2>
        <Segments label="Loot per" value={per} options={PER} onChange={setPer} />
      </div>
      <Bars key={per} bars={per === "day" ? perDay(days) : single} />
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
    const total = (of: "gold" | "elixir" | "dark_elixir") =>
      those.reduce((all, one) => all + (one.gained[of] ?? 0), 0);
    const count = those.reduce((all, one) => all + one.attacks, 0);
    const title = `${day.format(date)}, ${count} ${count === 1 ? "attack" : "attacks"}`;
    return {
      key,
      short: day.format(date),
      title,
      gold: total("gold"),
      elixir: total("elixir"),
      dark: total("dark_elixir"),
    };
  });
}

function Row({ attack, named }: { attack: Attack; named: boolean }) {
  const { at, village, account, gained, damage, seconds } = attack;
  return (
    <li className="flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-line px-3.5 py-2.5 sm:gap-x-5 first:border-0">
      <time className="text-muted sm:w-24">{when(at)}</time>
      <span className="flex flex-1 flex-wrap gap-y-1 max-sm:order-1 max-sm:basis-full *:w-1/3 sm:*:w-28">
        <Amount of={village === "builder" ? "builder_gold" : "gold"} value={gained.gold} />
        {village === "home" ? (
          <Amount of="elixir" value={gained.elixir} />
        ) : (
          <span className="whitespace-nowrap text-muted">Builder Base</span>
        )}
        {gained.dark_elixir !== null && <Amount of="dark_elixir" value={gained.dark_elixir} />}
      </span>
      {named && account && (
        <span className="flex min-w-0 max-sm:flex-1">
          <AccountName id={account} />
        </span>
      )}
      <span className="ml-auto text-right sm:w-24">
        <span className="font-semibold">{damage}%</span>
        <span className="text-muted"> {seconds} s</span>
      </span>
    </li>
  );
}
