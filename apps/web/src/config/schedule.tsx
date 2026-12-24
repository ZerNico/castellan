// When the bot plays, and what interrupts it. Outside of the times the game is closed.

import { Toggle, ToggleGroup } from "@ui-sdk/react/toggle";
import type { Breaks, Weekday, Hours, Range, Recovery } from "../generated";
import { Button } from "../ui/button";
import { Card, SwitchCard } from "../ui/card";
import { NumberField, RangeField, RemoveButton, Row, TimeField } from "../ui/controls";
import { clock } from "../ui/format";
import { useLast } from "../ui/remember";
import type { SectionProps } from "./sections";

const WEEK: Weekday[] = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
  "sunday",
];

/** What times start with, and hours between restarts. */
const TIMES: Hours = { from: 8 * 60, to: 23 * 60, days: WEEK };
const RESTART = 6;
const BREAKS: Breaks = { play: { from: 60, to: 120 }, rest: { from: 10, to: 30 } };

export function Schedule({ config: { playing, breaks, recovery }, save }: SectionProps) {
  const setTimes = (next: Hours[]) => save({ playing: next });
  const lastTimes = useLast(playing.length ? playing : null, [TIMES]);
  const lastBreaks = useLast(breaks, BREAKS);
  const lastRestart = useLast(recovery.restart, RESTART);
  const set = (change: Partial<Recovery>) => save({ recovery: { ...recovery, ...change } });
  return (
    <>
      <SwitchCard
        title="Only play at certain times"
        on={playing.length > 0}
        onChange={(on) => setTimes(on ? lastTimes : [])}
      >
        {playing.map((hours, i) => (
          // They have no name, only their place.
          <div key={i} className="flex flex-wrap items-center gap-2 border-b border-line py-2">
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
            <Days
              value={hours.days}
              onChange={(days) => setTimes(playing.with(i, { ...hours, days }))}
            />
            {playing.length > 1 && (
              <RemoveButton
                label={`Remove ${clock(hours.from)} to ${clock(hours.to)}`}
                onClick={() => setTimes(playing.toSpliced(i, 1))}
              />
            )}
          </div>
        ))}
        <div className="mt-3">
          <Button onClick={() => setTimes([...playing, TIMES])}>Add times</Button>
        </div>
      </SwitchCard>
      <SwitchCard
        title="Take breaks"
        on={breaks !== null}
        onChange={(on) => save({ breaks: on ? lastBreaks : null })}
      >
        {breaks && (
          <>
            <Row label="Minutes to play">
              <Minutes
                label="Minutes to play"
                value={breaks.play}
                onChange={(play) => save({ breaks: { ...breaks, play } })}
              />
            </Row>
            <Row label="Minutes to rest">
              <Minutes
                label="Minutes to rest"
                value={breaks.rest}
                onChange={(rest) => save({ breaks: { ...breaks, rest } })}
              />
            </Row>
          </>
        )}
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
        onChange={(on) => set({ restart: on ? lastRestart : null })}
      >
        <Row label="Hours between restarts">
          <NumberField
            value={recovery.restart ?? lastRestart}
            min={1}
            max={48}
            onChange={(restart) => set({ restart })}
          />
        </Row>
      </SwitchCard>
    </>
  );
}

/** The days on which times begin, one at least. */
function Days({ value, onChange }: { value: Weekday[]; onChange: (value: Weekday[]) => void }) {
  return (
    <ToggleGroup
      multiple
      aria-label="Days"
      value={value}
      onValueChange={(next) =>
        next.length > 0 && onChange(WEEK.filter((day) => next.includes(day)))
      }
      className="flex gap-1"
    >
      {WEEK.map((day) => (
        <Toggle
          key={day}
          value={day}
          aria-label={day[0]?.toUpperCase() + day.slice(1)}
          className="size-9 rounded-lg text-muted capitalize data-pressed:bg-accent data-pressed:text-white"
        >
          {day.slice(0, 2)}
        </Toggle>
      ))}
    </ToggleGroup>
  );
}

function Minutes(props: { label: string; value: Range; onChange: (value: Range) => void }) {
  return <RangeField min={1} max={1440} {...props} />;
}
