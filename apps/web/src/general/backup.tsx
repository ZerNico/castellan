// All accounts and settings as one file, to keep or for another computer.

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { backup, type Backup as File } from "../generated";
import { restoreMutation } from "../generated/@tanstack/react-query.gen";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { Confirm } from "../ui/confirm";
import { openJson, saveFile } from "../ui/file";
import { Problem } from "../ui/problem";

export function Backup() {
  const queries = useQueryClient();
  const [file, setFile] = useState<File | null>(null);
  const save = useMutation({
    mutationFn: async () => {
      const { data } = await backup({ throwOnError: true });
      const day = new Date().toLocaleDateString("sv-SE");
      saveFile(`castellan-${day}.json`, JSON.stringify(data), "application/json");
    },
  });
  const open = useMutation({
    mutationFn: async () => setFile((await openJson()) as File | null),
  });
  const restore = useMutation({
    ...restoreMutation(),
    onSuccess: () => queries.invalidateQueries(),
  });
  return (
    <Card title="Backup">
      <p className="mb-3 text-muted">
        All accounts and settings. Alerts and stats are not included.
      </p>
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
        about="All accounts and settings will be replaced, and all bots stop."
        action="Restore"
        open={file !== null}
        onClose={() => setFile(null)}
        onConfirm={() => file && restore.mutate({ body: file })}
      />
    </Card>
  );
}
