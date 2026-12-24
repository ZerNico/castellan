// Asks before something is deleted.

import {
  AlertDialog,
  AlertDialogClose,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogTitle,
} from "@ui-sdk/react/alert-dialog";
import { type ReactElement, useState } from "react";
import { Button, buttonClass } from "./button";

/** Where windows are and what they look like. */
export const windowClass =
  "fixed inset-0 m-auto h-fit w-80 max-w-[calc(100%-2rem)] rounded-xl bg-card p-4 text-fg shadow-xl backdrop:bg-black/40";

export function ConfirmDelete({
  name,
  open,
  onClose,
  onDelete,
}: {
  name: string;
  open: boolean;
  onClose: () => void;
  onDelete: () => void;
}) {
  return (
    <AlertDialog open={open} onOpenChange={(next) => !next && onClose()}>
      <AlertDialogContent className={windowClass}>
        <AlertDialogTitle className="font-semibold">Delete {name}?</AlertDialogTitle>
        <AlertDialogDescription className="mt-1 text-muted">
          This can&apos;t be undone.
        </AlertDialogDescription>
        <div className="mt-4 flex justify-end gap-2">
          <AlertDialogClose className={buttonClass("plain")}>Cancel</AlertDialogClose>
          <AlertDialogClose className={buttonClass("danger")} onClick={onDelete}>
            Delete
          </AlertDialogClose>
        </div>
      </AlertDialogContent>
    </AlertDialog>
  );
}

/** A button that asks first. `children` gives one of its own by what opens the question. */
export function DeleteButton({
  name,
  label = "Delete",
  onDelete,
  children,
}: {
  name: string;
  label?: string;
  onDelete: () => void;
  children?: (ask: () => void) => ReactElement;
}) {
  const [asking, setAsking] = useState(false);
  const ask = () => setAsking(true);
  return (
    <>
      {children ? children(ask) : <Button onClick={ask}>{label}</Button>}
      <ConfirmDelete
        name={name}
        open={asking}
        onClose={() => setAsking(false)}
        onDelete={onDelete}
      />
    </>
  );
}
