// When the bot plays. Outside of it the game is closed.

import type { Hours } from "../generated";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { RemoveButton, TimeField } from "../ui/controls";
import { clock } from "../ui/format";
import type { SectionProps } from "./sections";

export function PlayingTimes({ config: { playing }, save }: SectionProps) {
  const set = (next: Hours[]) => save({ playing: next });
  return (
    <Card>
      {!playing.length && <p className="mb-3 text-muted">Plays all day</p>}
      {playing.map((hours, i) => (
        // They have no name, only their place.
        <div key={i} className="flex min-h-12 items-center gap-2 border-b border-line">
          <TimeField
            label="From"
            value={hours.from}
            onChange={(from) => set(playing.with(i, { ...hours, from }))}
          />
          –
          <TimeField
            label="To"
            value={hours.to}
            onChange={(to) => set(playing.with(i, { ...hours, to }))}
          />
          <span className="flex-1 text-muted">{hours.to < hours.from && "next day"}</span>
          <RemoveButton
            label={`Remove ${clock(hours.from)} to ${clock(hours.to)}`}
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
