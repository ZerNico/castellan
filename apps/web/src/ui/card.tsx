import type { ReactNode } from "react";
import { Switch } from "./controls";

/** A card with a switch. What's in it only shows while it's on. */
export function SwitchCard({
  title,
  on,
  onChange,
  children,
}: {
  title: string;
  on: boolean;
  onChange: (on: boolean) => void;
  children?: ReactNode;
}) {
  return (
    <section className="min-w-0 rounded-xl border border-line bg-card p-3.5">
      <label className="flex items-center justify-between gap-3 font-semibold">
        <h2>{title}</h2>
        <Switch checked={on} onChange={onChange} />
      </label>
      {on && children && <div className="mt-3 border-t border-line pt-1">{children}</div>}
    </section>
  );
}

export function Card({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="min-w-0 rounded-xl border border-line bg-card p-3.5">
      {title && <h2 className="mb-2 font-semibold">{title}</h2>}
      {children}
    </section>
  );
}
