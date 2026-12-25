// Settings as files, to pass them on.

import type { Config } from "../generated";
import { openJson, saveFile } from "../ui/file";

export function exportConfig(name: string, config: Config) {
  const file = `${name.replaceAll(/[^\p{L}\p{N} _-]/gu, "")}.json`;
  saveFile(file, JSON.stringify({ name, config }, null, 2), "application/json");
}

/** Lets the user choose a file. The server checks what's in it. */
export async function importConfig(): Promise<Config | null> {
  const file = await openJson();
  if (!file) return null;
  const config = (file.data as { config?: Config } | null)?.config;
  if (!config) throw new Error("No settings found in this file");
  // Scripts aren't in the file.
  for (const rule of config.farming?.rules ?? []) rule.script = null;
  if (config.builder) config.builder.script = null;
  return config;
}
