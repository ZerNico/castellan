// What's in an entry of a list that opens, like a rule or a limit.

import { ChevronDownIcon } from "lucide-react";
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
      <div className="flex items-center pl-3.5">
        <Switch label={`Use ${name}`} checked={on} onChange={onSwitch} />
        <button
          type="button"
          aria-expanded={open}
          onClick={onOpen}
          className="group flex min-w-0 flex-1 items-center gap-3 rounded-xl p-3.5 pl-3 text-left"
        >
          <span className="min-w-0 flex-1">
            <span className="block truncate font-semibold">{name}</span>
            <span className="block truncate text-muted">{about}</span>
          </span>
          <ChevronDownIcon
            aria-hidden="true"
            className="size-5 shrink-0 text-muted transition-transform group-hover:text-fg group-aria-expanded:rotate-180"
          />
        </button>
      </div>
      {open && <div className="grid gap-4 border-t border-line p-3.5">{children}</div>}
    </section>
  );
}
