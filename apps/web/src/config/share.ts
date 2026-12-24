// Settings as files, to pass them on.

import type { Config } from "../generated";
import { saveFile } from "../ui/file";

export function exportConfig(name: string, config: Config) {
  const file = `${name.replaceAll(/[^\p{L}\p{N} _-]/gu, "")}.json`;
  saveFile(file, JSON.stringify({ name, config }, null, 2), "application/json");
}

/** Lets the user choose a file. The server checks what's in it. */
export function importConfig(): Promise<Config | null> {
  return new Promise((resolve, reject) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = ".json,application/json";
    input.addEventListener("cancel", () => resolve(null));
    input.addEventListener("change", () => {
      const file = input.files?.[0];
      if (!file) return resolve(null);
      file
        .text()
        .then((text) => {
          const { config } = JSON.parse(text) as { config: Config };
          // Scripts aren't in the file.
          for (const rule of config.farming?.rules ?? []) rule.script = null;
          if (config.builder) config.builder.script = null;
          resolve(config);
        })
        .catch(() => reject(new Error("There are no settings in this file")));
    });
    input.click();
  });
}
