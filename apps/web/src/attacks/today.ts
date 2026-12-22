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
