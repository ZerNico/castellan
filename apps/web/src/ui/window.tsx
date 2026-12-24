import { Dialog, DialogClose, DialogContent, DialogTitle } from "@ui-sdk/react/dialog";
import { XIcon } from "lucide-react";
import type { ReactNode } from "react";

/** The larger windows. What's in them scrolls if there's too much of it. */
export const largeClass =
  "fixed inset-0 m-auto flex h-fit max-h-[calc(100%-2rem)] w-120 max-w-[calc(100%-2rem)] flex-col overflow-y-auto rounded-xl bg-card p-5 text-fg shadow-xl backdrop:bg-black/40";

/** One that's open for as long as it's rendered. */
export function Window({
  title,
  onClose,
  children,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
}) {
  return (
    <Dialog open onOpenChange={(next) => !next && onClose()}>
      <DialogContent initialFocus="content" className={`${largeClass} outline-none`}>
        <div className="mb-2 flex items-center justify-between gap-3">
          <DialogTitle className="min-w-0 truncate text-lg font-semibold">{title}</DialogTitle>
          <DialogClose
            aria-label="Close"
            className="-mr-2 grid size-9 shrink-0 place-items-center rounded-lg text-muted hover:bg-page hover:text-fg"
          >
            <XIcon aria-hidden="true" className="size-4.5" />
          </DialogClose>
        </div>
        {children}
      </DialogContent>
    </Dialog>
  );
}
