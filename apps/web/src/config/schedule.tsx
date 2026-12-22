// When the bot plays, and what interrupts it. Outside of the times the game is closed.

import type { Hours, Recovery } from "../generated";
import { Button } from "../ui/button";
import { Card, SwitchCard } from "../ui/card";
import { NumberField, RemoveButton, Row, TimeField } from "../ui/controls";
import { clock } from "../ui/format";
import type { SectionProps } from "./sections";

/** What times start with, and hours between restarts. */
const DAY: Hours = { from: 8 * 60, to: 23 * 60 };
const RESTART = 6;

export function Schedule({ config: { playing, recovery }, save }: SectionProps) {
  const setTimes = (next: Hours[]) => save({ playing: next });
  const set = (change: Partial<Recovery>) => save({ recovery: { ...recovery, ...change } });
  return (
    <>
      <SwitchCard
        title="Only play at certain times"
        on={playing.length > 0}
        onChange={(on) => setTimes(on ? [DAY] : [])}
      >
        {playing.map((hours, i) => (
          // They have no name, only their place.
          <div key={i} className="flex min-h-12 items-center gap-2 border-b border-line">
            <TimeField
              label="From"
              value={hours.from}
              onChange={(from) => setTimes(playing.with(i, { ...hours, from }))}
            />
            –
            <TimeField
              label="To"
              value={hours.to}
              onChange={(to) => setTimes(playing.with(i, { ...hours, to }))}
            />
            <span className="flex-1 text-muted">{hours.to < hours.from && "next day"}</span>
            {playing.length > 1 && (
              <RemoveButton
                label={`Remove ${clock(hours.from)} to ${clock(hours.to)}`}
                onClick={() => setTimes(playing.toSpliced(i, 1))}
              />
            )}
          </div>
        ))}
        <div className="mt-3">
          <Button onClick={() => setTimes([...playing, DAY])}>Add times</Button>
        </div>
      </SwitchCard>
      <Card title="When you play on another device">
        <Row label="Minutes to wait">
          <NumberField
            value={recovery.elsewhere}
            min={0}
            max={720}
            onChange={(elsewhere) => set({ elsewhere })}
          />
        </Row>
      </Card>
      <SwitchCard
        title="Restart the game regularly"
        on={recovery.restart !== null}
        onChange={(on) => set({ restart: on ? RESTART : null })}
      >
        <Row label="Hours between restarts">
          <NumberField
            value={recovery.restart ?? RESTART}
            min={1}
            max={48}
            onChange={(restart) => set({ restart })}
          />
        </Row>
      </SwitchCard>
    </>
  );
}
