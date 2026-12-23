// Asks before something is deleted.

import {
  AlertDialog,
  AlertDialogClose,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogTitle,
} from "@ui-sdk/react/alert-dialog";
import { buttonClass } from "./button";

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
