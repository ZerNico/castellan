// When the bot plays the account. While nobody plays the game is closed.

import { useParams } from "@tanstack/react-router";
import { useState } from "react";
import { Toggle, ToggleGroup } from "@ui-sdk/react/toggle";
import type { Hours, Weekday } from "../generated";
import { useDevice } from "../device";
import { DeviceWindow } from "../devices/window";
import { useAccounts } from "../ui/account";
import { Button } from "../ui/button";
import { Card, SwitchCard } from "../ui/card";
import { GroupRow, NumberField, RemoveButton, Row, TimeField } from "../ui/controls";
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

/** What times start with. */
const TIMES: Hours = { from: 8 * 60, to: 23 * 60, days: WEEK };

export function Schedule({ config: { playing, recovery }, save }: SectionProps) {
  const setTimes = (next: Hours[]) => save({ playing: next });
  const lastTimes = useLast(playing.length ? playing : null, [TIMES]);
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
      <Card title="When you play on another device">
        <Row label="Minutes to wait">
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

/** Breaks and the like close the game for every account, so they're set for the device. */
function ForDevice() {
  const { id } = useParams({ strict: false });
  const { devices } = useDevice();
  const [open, setOpen] = useState(false);
  const known = useAccounts().find(({ account }) => account.id === id);
  const device = devices.find(({ serial }) => serial === known?.serial);
  if (!device) return null;
  return (
    <Card title="For the whole device">
      <GroupRow label="Breaks, restarts and minutes per account">
        <Button onClick={() => setOpen(true)}>Open</Button>
      </GroupRow>
      {open && <DeviceWindow device={device} onClose={() => setOpen(false)} />}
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
