// All accounts and settings as one file, to keep or for another computer.

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { backup, type Backup as File, type Settings } from "../generated";
import { restoreMutation } from "../generated/@tanstack/react-query.gen";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { Confirm } from "../ui/confirm";
import { openJson, saveFile } from "../ui/file";
import { Problem } from "../ui/problem";

const count = (n: number, what: string) => `${n} ${what}${n === 1 ? "" : "s"}`;

const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** Enough to show what's in it. The server looks at all of it. */
function isBackup(data: unknown): data is File {
  if (!isObject(data) || typeof data["castellan"] !== "string") return false;
  const { settings, pictures } = data;
  if (!isObject(settings) || !isObject(pictures) || !isObject(settings["devices"])) return false;
  return Object.values(settings["devices"]).every(
    (setup) => isObject(setup) && Array.isArray(setup["accounts"] ?? []),
  );
}

function contents(file: File | undefined): string {
  const { devices = {} } = (file?.settings ?? {}) as Partial<Settings>;
  const accounts = Object.values(devices).flatMap((setup) => setup.accounts ?? []).length;
  return `${count(accounts, "account")} on ${count(Object.keys(devices).length, "device")}`;
}

export function Backup() {
  const queries = useQueryClient();
  const [file, setFile] = useState<{ name: string; data: File } | null>(null);
  const save = useMutation({
    mutationFn: async () => {
      const { data } = await backup({ throwOnError: true });
      const day = new Date().toLocaleDateString("sv-SE");
      saveFile(`castellan-${day}.json`, JSON.stringify(data), "application/json");
    },
  });
  const open = useMutation({
    mutationFn: async () => {
      const chosen = await openJson();
      if (!chosen) return;
      if (!isBackup(chosen.data)) throw new Error("This isn't a backup");
      setFile({ name: chosen.name, data: chosen.data });
    },
  });
  const restore = useMutation({
    ...restoreMutation(),
    onSuccess: () => queries.invalidateQueries(),
  });
  return (
    <Card title="Backup">
      <p className="mb-3 text-muted">Accounts and settings, without alerts and stats</p>
      <div className="flex flex-wrap items-center gap-2">
        <Button onClick={() => save.mutateAsync().catch(() => {})}>Save backup</Button>
        <Button
          onClick={() => {
            restore.reset();
            return open.mutateAsync().catch(() => {});
          }}
        >
          Restore
        </Button>
        {restore.isSuccess && <span role="status">Restored</span>}
      </div>
      <Problem error={save.error ?? open.error ?? restore.error} />
      <Confirm
        title="Restore this backup?"
        about={`${file?.name}, ${contents(file?.data)}. It replaces everything here, and all bots stop.`}
        action="Restore"
        open={file !== null}
        onClose={() => setFile(null)}
        onConfirm={() => file && restore.mutate({ body: file.data })}
      />
    </Card>
  );
}
