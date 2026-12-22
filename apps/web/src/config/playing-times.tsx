// When the bot plays. Outside of it the game is closed.

import type { Hours } from "../generated";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { RemoveButton } from "../ui/controls";
import type { SectionProps } from "./sections";

const text = (minutes: number) =>
  [Math.floor(minutes / 60), minutes % 60].map((part) => String(part).padStart(2, "0")).join(":");

export function PlayingTimes({ config: { playing }, save }: SectionProps) {
  const set = (next: Hours[]) => save({ playing: next });
  return (
    <Card>
      {!playing.length && <p className="mb-3 text-muted">Plays all day</p>}
      {playing.map((hours, i) => (
        // They have no name, only their place.
        <div key={i} className="flex min-h-12 items-center gap-2 border-b border-line">
          <Time
            label="From"
            value={hours.from}
            onChange={(from) => set(playing.with(i, { ...hours, from }))}
          />
          –
          <Time
            label="To"
            value={hours.to}
            onChange={(to) => set(playing.with(i, { ...hours, to }))}
          />
          <span className="flex-1 text-muted">{hours.to < hours.from && "next day"}</span>
          <RemoveButton
            label={`Remove ${text(hours.from)} to ${text(hours.to)}`}
            onClick={() => set(playing.toSpliced(i, 1))}
          />
        </div>
      ))}
      <div className={playing.length ? "mt-3" : ""}>
        <Button onClick={() => set([...playing, { from: 8 * 60, to: 23 * 60 }])}>Add times</Button>
      </div>
    </Card>
  );
}

function Time({
  label,
  value,
  onChange,
}: {
  label: string;
  value: number;
  onChange: (value: number) => void;
}) {
  return (
    <input
      type="time"
      aria-label={label}
      value={text(value)}
      onChange={(event) => {
        const [hour, minute] = event.target.value.split(":").map(Number);
        // It's empty while it's being typed.
        if (hour !== undefined && minute !== undefined) onChange(hour * 60 + minute);
      }}
      className="h-9 rounded-lg border border-line bg-white px-2.5 text-base sm:text-sm"
    />
  );
}
