import { number } from "../ui/format";

export type Bar = { key: string; title: string; gold: number; elixir: number };

/** Gold below elixir. */
export function Bars({ bars }: { bars: Bar[] }) {
  const most = Math.max(1, ...bars.map(({ gold, elixir }) => gold + elixir));
  return (
    <>
      <ul className="flex h-32 items-end gap-1 border-b border-line">
        {bars.map(({ key, title, gold, elixir }) => {
          const about = `${title}: ${number(gold)} gold, ${number(elixir)} elixir`;
          return (
            <li
              key={key}
              title={about}
              className="flex h-full max-w-14 flex-1 flex-col justify-end gap-0.5 hover:opacity-75"
            >
              <span className="sr-only">{about}</span>
              <span
                className="rounded-t bg-elixir"
                style={{ height: `${(elixir / most) * 97}%` }}
              />
              <span className="bg-gold" style={{ height: `${(gold / most) * 97}%` }} />
            </li>
          );
        })}
      </ul>
      <p className="mt-2 flex gap-4 text-muted">
        <span className="inline-flex items-center gap-1.5">
          <span className="size-2.5 rounded-full bg-gold" /> Gold
        </span>
        <span className="inline-flex items-center gap-1.5">
          <span className="size-2.5 rounded-full bg-elixir" /> Elixir
        </span>
        <span className="ml-auto">Highest {number(most)}</span>
      </p>
    </>
  );
}
