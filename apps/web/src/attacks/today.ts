import type { Attack, Loot } from "../generated";

export function isToday(at: number): boolean {
  return new Date(at).toDateString() === new Date().toDateString();
}

/** What attacks brought together. */
export function sum(attacks: Attack[]): Loot {
  const total = (of: keyof Loot) => attacks.reduce((all, { gained }) => all + (gained[of] ?? 0), 0);
  const dark = attacks.some(({ gained }) => gained.dark_elixir !== null);
  return {
    gold: total("gold"),
    elixir: total("elixir"),
    dark_elixir: dark ? total("dark_elixir") : null,
  };
}

/** Longer breaks between attacks don't count as playing. */
const BREAK = 10 * 60_000;

/** Gold and elixir in an hour of playing, or `null` if it's too early to tell. */
export function perHour(attacks: Attack[]): number | null {
  const sorted = attacks.toSorted((a, b) => a.at - b.at);
  // What an attack brought belongs to the time since the one before.
  const known = sorted.slice(1).flatMap((attack, i) => {
    const time = attack.at - (sorted[i]?.at ?? attack.at);
    return time < BREAK ? [{ time, gained: attack.gained.gold + attack.gained.elixir }] : [];
  });
  const time = known.reduce((all, one) => all + one.time, 0);
  const gained = known.reduce((all, one) => all + one.gained, 0);
  return known.length < 2 || !time ? null : Math.round((gained / time) * 3_600_000);
}
