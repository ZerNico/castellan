// Which config is open, and what can be done with it as a whole.

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AlertDialog,
  AlertDialogClose,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogTitle,
} from "@ui-sdk/react/alert-dialog";
import { Dialog, DialogContent, DialogTitle } from "@ui-sdk/react/dialog";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/react/menu";
import { EllipsisIcon } from "lucide-react";
import { useState } from "react";
import type { Named, NewConfig } from "../generated";
import { addConfigMutation, settingsOptions } from "../generated/@tanstack/react-query.gen";
import { message } from "../settings";
import { Button, buttonClass } from "../ui/button";
import { Choice, field, option, popup } from "../ui/controls";
import { exportConfig, importConfig } from "./share";

const box =
  "fixed inset-0 m-auto h-fit w-80 max-w-[calc(100%-2rem)] rounded-xl bg-card p-4 text-fg shadow-xl backdrop:bg-black/40";

export function Header({
  named,
  section,
  configs,
  onRename,
  onRemove,
}: {
  named: Named;
  section: string;
  configs: Named[];
  onRename: (name: string) => void;
  onRemove: () => Promise<unknown>;
}) {
  const navigate = useNavigate();
  const queries = useQueryClient();
  const add = useMutation(addConfigMutation());
  const [asking, setAsking] = useState<"name" | "delete" | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const open = (id: string) => navigate({ to: "/config/$id/$section", params: { id, section } });
  const create = async (body: NewConfig | null) => {
    if (!body) return;
    const { id } = await add.mutateAsync({ body });
    await queries.invalidateQueries({ queryKey: settingsOptions().queryKey });
    await open(id);
  };
  const act = async (what: string) => {
    setProblem(null);
    try {
      if (what === "rename") setAsking("name");
      if (what === "copy") await create({ name: `${named.name} copy`, config: named.config });
      if (what === "new") await create({ name: "New config", config: null });
      if (what === "export") exportConfig(named);
      if (what === "import") await create(await importConfig());
      if (what === "delete") setAsking("delete");
    } catch (error) {
      setProblem(message(error));
    }
  };
  return (
    <div className="flex flex-wrap items-center gap-2">
      <Choice
        label="Config"
        value={named.id}
        options={configs.map(({ id, name }) => ({ value: id, label: name }))}
        onChange={(id) => void open(id)}
      />
      <Menu onAction={(what) => void act(what)}>
        <MenuTrigger
          aria-label="Config actions"
          className="grid size-9 place-items-center rounded-lg border border-line bg-card hover:bg-page"
        >
          <EllipsisIcon aria-hidden="true" className="size-4" />
        </MenuTrigger>
        <MenuContent className={`${popup} min-w-40`}>
          {[
            ["rename", "Rename"],
            ["new", "New config"],
            ["copy", "Copy"],
            ["export", "Export to a file"],
            ["import", "Import from a file"],
            ...(configs.length > 1 ? [["delete", "Delete"]] : []),
          ].map(([value, label]) => (
            <MenuItem
              key={value}
              value={value}
              className={`${option} ${value === "delete" ? "text-danger" : ""}`}
            >
              {label}
            </MenuItem>
          ))}
        </MenuContent>
      </Menu>
      {problem && (
        <p role="alert" className="text-danger">
          {problem}
        </p>
      )}
      <Dialog open={asking === "name"} onOpenChange={(next) => !next && setAsking(null)}>
        <DialogContent className={box}>
          <DialogTitle className="font-semibold">Name of the config</DialogTitle>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              const name = new FormData(event.currentTarget).get("name");
              if (typeof name === "string" && name.trim()) onRename(name.trim());
              setAsking(null);
            }}
          >
            <input
              name="name"
              aria-label="Name"
              defaultValue={named.name}
              className={`${field} mt-3 w-full`}
            />
            <div className="mt-4 flex justify-end gap-2">
              <Button onClick={() => setAsking(null)}>Cancel</Button>
              <Button type="submit" variant="primary">
                Save
              </Button>
            </div>
          </form>
        </DialogContent>
      </Dialog>
      <AlertDialog open={asking === "delete"} onOpenChange={(next) => !next && setAsking(null)}>
        <AlertDialogContent className={box}>
          <AlertDialogTitle className="font-semibold">Delete {named.name}?</AlertDialogTitle>
          <AlertDialogDescription className="mt-1 text-muted">
            This can&apos;t be undone.
          </AlertDialogDescription>
          <div className="mt-4 flex justify-end gap-2">
            <AlertDialogClose className={buttonClass("plain")}>Cancel</AlertDialogClose>
            <AlertDialogClose
              className={buttonClass("danger")}
              onClick={() => void onRemove().catch(() => {})}
            >
              Delete
            </AlertDialogClose>
          </div>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
