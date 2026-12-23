// Where the bot sees units while a script plays, drawn over the video.

import { useQuery } from "@tanstack/react-query";
import { useDevice } from "../device";
import type { Spot } from "../generated";

/** Events fill it, there's nothing to load. */
export const unitsKey = (serial: string) => ["units", serial];

/** Bright, because they're on grass. */
const COLORS = [
  "#ffd43b",
  "#4dabf7",
  "#ff8787",
  "#e599f7",
  "#ffffff",
  "#ffa94d",
  "#66d9e8",
  "#b2f2bb",
];

/** In the order they were first seen, so nobody changes color when others join. */
const known: string[] = [];

const colorOf = (name: string) => {
  if (!known.includes(name)) known.push(name);
  return COLORS[known.indexOf(name) % COLORS.length];
};

export function Units({ serial }: { serial: string }) {
  const { device } = useDevice();
  const { data: units = [] } = useQuery<Spot[]>({
    queryKey: unitsKey(serial),
    queryFn: () => [],
    enabled: false,
  });
  if (!units.length || device?.bot.doing !== "attacking") return null;
  const ours = units.filter((unit) => unit.ours);
  const counts = new Map<string, number>();
  for (const { name } of ours) counts.set(name, (counts.get(name) ?? 0) + 1);
  const names = [...counts.keys()].toSorted();
  return (
    <div className="pointer-events-none absolute inset-0">
      <svg aria-hidden="true" className="absolute inset-0 size-full">
        {units.map(({ name, ours: mine, x, y }, i) => (
          <circle
            // They have no name of their own.
            key={i}
            cx={`${x * 100}%`}
            cy={`${y * 100}%`}
            r={4}
            fill={mine ? colorOf(name) : "none"}
            stroke={mine ? "#000000" : "#ff3b30"}
            strokeWidth={mine ? 1 : 2}
          />
        ))}
      </svg>
      <ul className="absolute bottom-[21%] left-1/2 flex w-max max-w-[95%] -translate-x-1/2 flex-wrap justify-center gap-x-3 rounded-lg bg-black/65 px-2.5 py-1 text-xs text-white">
        {names.map((name) => (
          <li key={name} className="flex items-center gap-1.5">
            <span className="size-2 rounded-full" style={{ backgroundColor: colorOf(name) }} />
            {counts.get(name)} {name}
          </li>
        ))}
      </ul>
    </div>
  );
}
