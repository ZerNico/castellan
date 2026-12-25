// Loot as bars. One is chosen, by pointing, a tap or the arrow keys, and told below.

import { type KeyboardEvent, useState } from "react";
import { Amount } from "../ui/amount";
import { number } from "../ui/format";

export type Bar = {
  key: string;
  /** Under the first and the last one. */
  short: string;
  title: string;
  gold: number;
  elixir: number;
  dark: number;
};

/** Gold below elixir, or only dark elixir. */
export function Bars({ bars, dark }: { bars: Bar[]; dark: boolean }) {
  const [chosen, setChosen] = useState<string | null>(null);
  const of = (bar: Bar) => (dark ? bar.dark : bar.gold + bar.elixir);
  const most = Math.max(1, ...bars.map(of));
  const at = bars.findIndex(({ key }) => key === chosen);
  const shown = bars[at] ?? bars.at(-1);
  const move = (event: KeyboardEvent) => {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!by) return;
    event.preventDefault();
    const next = bars[Math.min(bars.length - 1, Math.max(0, (at < 0 ? bars.length - 1 : at) + by))];
    if (next) setChosen(next.key);
  };
  if (!shown) return <p className="text-muted">No attacks yet</p>;
  return (
    <>
      <div
        role="listbox"
        aria-label="Loot"
        aria-orientation="horizontal"
        aria-activedescendant={`bar-${shown.key}`}
        tabIndex={0}
        onKeyDown={move}
        className="flex h-32 items-end border-b border-line"
      >
        {bars.map((bar) => (
          <div
            key={bar.key}
            id={`bar-${bar.key}`}
            role="option"
            aria-selected={bar === shown}
            aria-label={
              dark
                ? `${bar.title}, ${number(bar.dark)} dark elixir`
                : `${bar.title}, ${number(bar.gold)} gold, ${number(bar.elixir)} elixir`
            }
            onPointerEnter={() => setChosen(bar.key)}
            onClick={() => setChosen(bar.key)}
            className="flex h-full max-w-14 min-w-0 flex-1 flex-col justify-end gap-0.5 rounded-t px-0.5 aria-selected:bg-tint"
          >
            {dark ? (
              <span
                className="rounded-t bg-dark"
                style={{ height: `${(bar.dark / most) * 97}%` }}
              />
            ) : (
              <>
                <span
                  className="rounded-t bg-elixir"
                  style={{ height: `${(bar.elixir / most) * 97}%` }}
                />
                <span className="bg-gold" style={{ height: `${(bar.gold / most) * 97}%` }} />
              </>
            )}
          </div>
        ))}
      </div>
      <div className="mt-1 flex justify-between text-muted">
        <span>{bars[0]?.short}</span>
        {bars.length > 1 && <span>{bars.at(-1)?.short}</span>}
      </div>
      <div className="mt-2 flex min-h-11 flex-wrap items-center gap-x-4 gap-y-1 sm:min-h-5">
        <span className="font-semibold max-sm:w-full">{shown.title}</span>
        {dark ? (
          <Amount of="dark_elixir" value={shown.dark} />
        ) : (
          <>
            <Amount of="gold" value={shown.gold} />
            <Amount of="elixir" value={shown.elixir} />
          </>
        )}
      </div>
    </>
  );
}
