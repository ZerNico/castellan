// One of several entries that open below each other, like a rule or a limit.

import { ChevronDownIcon, ChevronUpIcon } from "lucide-react";
import type { ReactNode } from "react";
import { Switch } from "../ui/controls";

export function ListCard({
  name,
  about,
  on,
  onSwitch,
  open,
  onOpen,
  onMove,
  children,
}: {
  name: string;
  about: string;
  on: boolean;
  onSwitch: (on: boolean) => void;
  open: boolean;
  onOpen: () => void;
  /** Only if the order matters and there's more than one. */
  onMove?: (by: -1 | 1) => void;
  children: ReactNode;
}) {
  const small = "grid size-9 place-items-center rounded-lg text-muted hover:bg-page hover:text-fg";
  return (
    <section className="rounded-xl border border-line bg-card">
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
        {onMove && (
          <span className="flex">
            <button type="button" aria-label="Move up" onClick={() => onMove(-1)} className={small}>
              <ChevronUpIcon aria-hidden="true" className="size-4" />
            </button>
            <button
              type="button"
              aria-label="Move down"
              onClick={() => onMove(1)}
              className={small}
            >
              <ChevronDownIcon aria-hidden="true" className="size-4" />
            </button>
          </span>
        )}
      </div>
      {open && <div className="grid gap-4 border-t border-line p-3.5">{children}</div>}
    </section>
  );
}
