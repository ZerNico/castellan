// Configs as files, to pass them on.

import type { Named, NewConfig } from "../generated";
import { saveFile } from "../ui/file";

export function exportConfig({ name, config }: Named) {
  const file = `${name.replaceAll(/[^\p{L}\p{N} _-]/gu, "")}.json`;
  saveFile(file, JSON.stringify({ name, config }, null, 2), "application/json");
}

/** Lets the user choose a file. The server checks what's in it. */
export function importConfig(): Promise<NewConfig | null> {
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
          const { name, config } = JSON.parse(text) as NewConfig;
          // Scripts aren't in the file.
          for (const rule of config?.farming?.rules ?? []) rule.script = null;
          if (config?.builder) config.builder.script = null;
          resolve({ name: name || file.name.replace(/\.json$/, ""), config });
        })
        .catch(() => reject(new Error("This isn't a config")));
    });
    input.click();
  });
}
