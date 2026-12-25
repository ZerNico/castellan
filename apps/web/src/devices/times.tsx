// When a device's game is closed or changes hands. It counts for all of its accounts.

import type { Breaks } from "../generated";
import { useSettings } from "../settings";
import { NumberField, RangeField, Row, Switch } from "../ui/controls";
import { useLast } from "../ui/remember";

const RESTART = 6;
const BREAKS: Breaks = { play: { from: 60, to: 120 }, rest: { from: 10, to: 30 } };
const MINUTES = { min: 1, max: 1440 };

export function Times({ serial }: { serial: string }) {
  const { setupOf, saveDevice } = useSettings();
  const setup = setupOf(serial);
  const { minutes, breaks, restart } = setup;
  const lastBreaks = useLast(`${serial} breaks`, breaks, BREAKS);
  const lastRestart = useLast(`${serial} restart`, restart, RESTART);
  const save = (change: Parameters<typeof saveDevice>[1]) => saveDevice(serial, change);
  return (
    <>
      {setup.accounts.length > 1 && (
        <Row label="Minutes per account">
          <NumberField
            value={minutes}
            min={5}
            max={1440}
            onChange={(next) => save({ minutes: next })}
          />
        </Row>
      )}
      <Row label="Take breaks">
        <Switch
          checked={breaks !== null}
          onChange={(on) => save({ breaks: on ? lastBreaks : null })}
        />
      </Row>
      {breaks && (
        <>
          <Row label="Play (min)">
            <RangeField
              label="Play (min)"
              {...MINUTES}
              value={breaks.play}
              onChange={(play) => save({ breaks: { ...breaks, play } })}
            />
          </Row>
          <Row label="Rest (min)">
            <RangeField
              label="Rest (min)"
              {...MINUTES}
              value={breaks.rest}
              onChange={(rest) => save({ breaks: { ...breaks, rest } })}
            />
          </Row>
        </>
      )}
      <Row label="Restart the game regularly">
        <Switch
          checked={restart !== null}
          onChange={(on) => save({ restart: on ? lastRestart : null })}
        />
      </Row>
      {restart !== null && (
        <Row label="Hours between restarts">
          <NumberField
            value={restart}
            min={1}
            max={48}
            onChange={(next) => save({ restart: next })}
          />
        </Row>
      )}
    </>
  );
}
