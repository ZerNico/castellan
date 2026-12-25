// Settings as files, to pass them on.

import type { Config } from "../generated";
import { openJson, saveFile } from "../ui/file";

/** Older files have none. */
const VERSION = 1;

export function exportConfig(name: string, config: Config) {
  const file = `${name.replaceAll(/[^\p{L}\p{N} _-]/gu, "")}.json`;
  saveFile(file, JSON.stringify({ version: VERSION, name, config }, null, 2), "application/json");
}

/** Lets the user choose a file. The server checks what's in it. */
export async function importConfig(): Promise<{ config: Config; scripts: boolean } | null> {
  const file = await openJson();
  if (!file) return null;
  const { config, version } = (file.data ?? {}) as { config?: Config; version?: number };
  if (!config) throw new Error("No settings found in this file");
  if (version === undefined) {
    // Walls only did something together with buildings.
    for (const upgrades of [config.upgrades, config.builder?.upgrades]) {
      if (
        upgrades?.walls &&
        (!upgrades.buildings?.on || upgrades.buildings.never?.includes("Wall"))
      )
        upgrades.walls = { ...upgrades.walls, on: false };
    }
  }
  // Scripts aren't in the file.
  const { farming, builder } = config;
  const played = [...(farming?.rules ?? []).map(({ script }) => script), farming?.ranked_script];
  const scripts = [...played, builder?.script].some(Boolean);
  for (const rule of config.farming?.rules ?? []) rule.script = null;
  if (config.farming) config.farming.ranked_script = null;
  if (config.builder) config.builder.script = null;
  return { config, scripts };
}
