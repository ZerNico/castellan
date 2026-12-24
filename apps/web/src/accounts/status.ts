import { deviceStatus } from "../device";
import type { Account, Day, Device, Loot } from "../generated";

/** What the bot does with an account, or why nothing. `null` if there's only the device's state
 * to tell. */
export function accountStatus({ id, on }: Account, device: Device): string | null {
  const { account, state, waits } = device.bot;
  if (!on) return "Off";
  if (state === "stopped") return null;
  const why = waits[id];
  if (account === id) return why ? `${deviceStatus(device)}, ${why}` : deviceStatus(device);
  if (why) return why[0]!.toUpperCase() + why.slice(1);
  return state === "playing" ? "Waiting for its turn" : null;
}

/** What an account won today, on all devices. */
export function lootToday(days: Day[], id: string): Loot | null {
  const today = new Date().toLocaleDateString("sv-SE");
  const those = days.filter(
    ({ account, date, attacks }) => account === id && date === today && attacks,
  );
  if (!those.length) return null;
  const total = (of: keyof Loot) => those.reduce((all, { gained }) => all + (gained[of] ?? 0), 0);
  return { gold: total("gold"), elixir: total("elixir"), dark_elixir: null };
}
