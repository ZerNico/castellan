// When the bot plays the account. While nobody plays the game is closed.

import { useParams } from "@tanstack/react-router";
import { Toggle, ToggleGroup } from "@ui-sdk/react/toggle";
import type { Hours, Weekday } from "../generated";
import { useNames } from "../device";
import { Times } from "../devices/times";
import { useAccounts } from "../ui/account";
import { Button } from "../ui/button";
import { Card, SwitchCard } from "../ui/card";
import { NumberField, RemoveButton, Row, TimeField } from "../ui/controls";
import { clock } from "../ui/format";
import { useLastSetting } from "../ui/remember";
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

/** What times start with. */
const TIMES: Hours = { from: 8 * 60, to: 23 * 60, days: WEEK };

export function Schedule({ config: { playing, visits, recovery }, save }: SectionProps) {
  const setTimes = (next: Hours[]) => save({ playing: next });
  const lastTimes = useLastSetting("times", playing.length ? playing : null, [TIMES]);
  return (
    <>
      <SwitchCard
        title="Limit playing times"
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
        title="Visit when an upgrade is done"
        on={visits}
        onChange={(next) => save({ visits: next })}
      />
      <Card title="Opened on another device">
        <Row label="Wait (min)">
          <NumberField
            value={recovery.elsewhere}
            min={0}
            max={720}
            onChange={(elsewhere) => save({ recovery: { ...recovery, elsewhere } })}
          />
        </Row>
      </Card>
      <ForDevice />
    </>
  );
}

/** Breaks and the like close the game for every account, so they're the device's. */
function ForDevice() {
  const { id } = useParams({ strict: false });
  const nameOf = useNames();
  const serial = useAccounts().find(({ account }) => account.id === id)?.serial;
  if (!serial) return null;
  return (
    <Card title={`Device: ${nameOf(serial)}`}>
      <Times serial={serial} />
    </Card>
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
