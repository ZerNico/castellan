// What's in an entry of a list that opens, like a rule or a limit.

import type { ReactNode } from "react";
import { Switch } from "../ui/controls";

export function ListCard({
  name,
  about,
  on,
  onSwitch,
  open,
  onOpen,
  children,
}: {
  name: string;
  about: string;
  on: boolean;
  onSwitch: (on: boolean) => void;
  open: boolean;
  onOpen: () => void;
  children: ReactNode;
}) {
  return (
    <section className="min-w-0 flex-1">
      <div className="flex items-center gap-3 p-3.5">
        <Switch label={`Use ${name}`} checked={on} onChange={onSwitch} />
        <button
          type="button"
          aria-expanded={open}
          onClick={onOpen}
          className="min-w-0 flex-1 rounded text-left"
        >
          <span className="block truncate font-semibold">{name}</span>
          <span className="block truncate text-muted">{about}</span>
        </button>
      </div>
      {open && <div className="grid gap-4 border-t border-line p-3.5">{children}</div>}
    </section>
  );
}
