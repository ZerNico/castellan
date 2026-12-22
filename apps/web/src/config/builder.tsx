// Visits to the Builder Base.

import type { Builder as Settings } from "../generated";
import { Card } from "../ui/card";
import { NumberField, Row, Switch } from "../ui/controls";
import type { SectionProps } from "./sections";

export function Builder({ config: { builder }, save }: SectionProps) {
  const set = (change: Partial<Settings>) => save({ builder: { ...builder, ...change } });
  return (
    <Card>
      <Row label="Visit the Builder Base">
        <Switch checked={builder.on} onChange={(on) => set({ on })} />
      </Row>
      <Row label="Hours between visits">
        <NumberField value={builder.every} min={1} max={48} onChange={(every) => set({ every })} />
      </Row>
      <Row label="Collect, also from the elixir cart">
        <Switch checked={builder.collect} onChange={(collect) => set({ collect })} />
      </Row>
      <Row label="Clock tower boost">
        <Switch checked={builder.boost} onChange={(boost) => set({ boost })} />
      </Row>
      <Row label="Battles per visit">
        <NumberField
          value={builder.battles}
          min={0}
          max={20}
          onChange={(battles) => set({ battles })}
        />
      </Row>
    </Card>
  );
}
