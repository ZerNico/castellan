import type { Attack } from "../generated";
import { Amount } from "../ui/amount";
import { Card } from "../ui/card";
import { number } from "../ui/format";
import { isToday, perHour, sum } from "./today";

/** What attacks brought since midnight. */
export function Today({ attacks }: { attacks: Attack[] }) {
  const today = attacks.filter(({ at }) => isToday(at));
  // The Builder Base has gold of its own, so it's only counted.
  const home = today.filter(({ village }) => village === "home");
  const builder = today.length - home.length;
  const { gold, elixir, dark_elixir } = sum(home);
  const hourly = perHour(home);
  const damage = home.reduce((all, attack) => all + attack.damage, 0) / home.length;
  const facts: [string, string | number][] = [
    ["Attacks", home.length],
    ["Gold and elixir per hour", hourly === null ? "–" : number(hourly)],
    ["Damage on average", home.length ? `${Math.round(damage)}%` : "–"],
    ...(builder ? [["Builder Base", builder] satisfies [string, number]] : []),
  ];
  return (
    <Card title="Today">
      <div className="grid gap-1 text-lg font-semibold">
        <Amount of="gold" value={gold} />
        <Amount of="elixir" value={elixir} />
        {dark_elixir !== null && <Amount of="dark_elixir" value={dark_elixir} />}
      </div>
      <dl className="mt-3 grid grid-cols-[1fr_auto] gap-y-1.5">
        {facts.map(([name, value]) => (
          <div key={name} className="contents">
            <dt className="text-muted">{name}</dt>
            <dd className="text-right font-semibold">{value}</dd>
          </div>
        ))}
      </dl>
    </Card>
  );
}
