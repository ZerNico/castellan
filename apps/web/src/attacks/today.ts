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
  const times = attacks.map(({ at }) => at).toSorted((a, b) => a - b);
  const played = times.slice(1).reduce((all, at, i) => {
    const gap = at - (times[i] ?? at);
    return all + (gap < BREAK ? gap : 0);
  }, 0);
  if (attacks.length < 3 || !played) return null;
  const { gold, elixir } = sum(attacks);
  return Math.round(((gold + elixir) / played) * 3_600_000);
}
