import type { ReactNode } from "react";
import { Switch } from "./controls";
import { Icon } from "./icon";

/** Rows have room of their own, so there's less above the first and below the last one. */
const snug = "has-[>[data-row]:last-child]:pb-1 has-[>[data-row]:first-child]:pt-1";

/** A card with a switch. What's in it only shows while it's on. */
export function SwitchCard({
  title,
  icon,
  on,
  onChange,
  children,
}: {
  title: string;
  /** The game's name of what it's about. */
  icon?: string;
  on: boolean;
  onChange: (on: boolean) => void;
  children?: ReactNode;
}) {
  return (
    <section className="min-w-0 rounded-xl border border-line bg-card p-3.5 has-[>div>[data-row]:last-child]:pb-1">
      <label className="flex items-center justify-between gap-3 font-semibold">
        <h2 className="flex min-w-0 items-center gap-2.5">
          {icon && <Icon name={icon} />}
          {title}
        </h2>
        <Switch checked={on} onChange={onChange} />
      </label>
      {on && children && <div className="mt-3 border-t border-line pt-1">{children}</div>}
    </section>
  );
}

export function Card({
  title,
  about,
  flush = false,
  children,
}: {
  title?: string;
  /** Without room around what's in it. */
  flush?: boolean;
  /** In a few words, beside the title. */
  about?: string;
  children: ReactNode;
}) {
  return (
    <section
      className={`min-w-0 rounded-xl border border-line bg-card ${flush ? "" : `p-3.5 ${snug}`}`}
    >
      {title && (
        <div className="mb-2 flex items-baseline justify-between gap-3">
          <h2 className="min-w-0 truncate font-semibold">{title}</h2>
          {about && <span className="shrink-0 text-muted">{about}</span>}
        </div>
      )}
      {children}
    </section>
  );
}
