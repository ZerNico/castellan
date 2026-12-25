// Asks before something is lost.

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

export function Confirm({
  title,
  about,
  action,
  open,
  onClose,
  onConfirm,
}: {
  title: string;
  /** What happens then. */
  about: string;
  action: string;
  open: boolean;
  onClose: () => void;
  onConfirm: () => void;
}) {
  return (
    <AlertDialog open={open} onOpenChange={(next) => !next && onClose()}>
      <AlertDialogContent className={windowClass}>
        <AlertDialogTitle className="font-semibold">{title}</AlertDialogTitle>
        <AlertDialogDescription className="mt-1 text-muted">{about}</AlertDialogDescription>
        <div className="mt-4 flex justify-end gap-2">
          <AlertDialogClose className={buttonClass("plain")}>Cancel</AlertDialogClose>
          <AlertDialogClose className={buttonClass("danger")} onClick={onConfirm}>
            {action}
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
  // Like its button says it, because what's removed here can still be there elsewhere.
  const verb = label.split(" ")[0] ?? label;
  return (
    <>
      {children ? children(ask) : <Button onClick={ask}>{label}</Button>}
      <Confirm
        title={`${verb} ${name}?`}
        about="This can't be undone."
        action={verb}
        open={asking}
        onClose={() => setAsking(false)}
        onConfirm={onDelete}
      />
    </>
  );
}
