// What happens when playing is interrupted.

import type { Recovery as Settings } from "../generated";
import { Card } from "../ui/card";
import { NumberField, Row, Switch } from "../ui/controls";
import type { SectionProps } from "./sections";

export function Recovery({ config: { recovery }, save }: SectionProps) {
  const set = (change: Partial<Settings>) => save({ recovery: { ...recovery, ...change } });
  return (
    <Card>
      <Row label="Minutes to wait when you play on another device">
        <NumberField
          value={recovery.elsewhere}
          min={0}
          max={720}
          onChange={(elsewhere) => set({ elsewhere })}
        />
      </Row>
      <Row label="Restart the game regularly">
        <Switch
          checked={recovery.restart !== null}
          onChange={(on) => set({ restart: on ? 6 : null })}
        />
      </Row>
      {recovery.restart !== null && (
        <Row label="Hours between restarts">
          <NumberField
            value={recovery.restart}
            min={1}
            max={48}
            onChange={(restart) => set({ restart })}
          />
        </Row>
      )}
    </Card>
  );
}
