// The Builder Base: visits, battles and upgrades there.

import type { Builder as Settings } from "../generated";
import { SwitchCard } from "../ui/card";
import { NumberField, Row, Switch } from "../ui/controls";
import { PlayedBy } from "./played-by";
import type { SectionProps } from "./sections";
import { Builders, Laboratory } from "./upgrades";

export function Builder({ config: { builder }, choices, save }: SectionProps) {
  const set = (change: Partial<Settings>) => save({ builder: { ...builder, ...change } });
  return (
    <>
      <SwitchCard title="Visit the Builder Base" on={builder.on} onChange={(on) => set({ on })}>
        <Row label="Hours between visits">
          <NumberField
            value={builder.every}
            min={1}
            max={48}
            onChange={(every) => set({ every })}
          />
        </Row>
        <Row label="Battle until the star bonus">
          <Switch checked={builder.star_bonus} onChange={(star_bonus) => set({ star_bonus })} />
        </Row>
        {!builder.star_bonus && (
          <Row label="Battles per visit">
            <NumberField
              value={builder.battles}
              min={0}
              max={20}
              onChange={(battles) => set({ battles })}
            />
          </Row>
        )}
        <PlayedBy
          village="builder"
          script={builder.script}
          onChange={(script) => set({ script })}
        />
        <Row label="Collect, also from the elixir cart">
          <Switch checked={builder.collect} onChange={(collect) => set({ collect })} />
        </Row>
        <Row label="Start the clock tower's boost">
          <Switch checked={builder.boost} onChange={(boost) => set({ boost })} />
        </Row>
      </SwitchCard>
      {builder.on && (
        <>
          <Builders
            hall="Builder Hall"
            upgrades={builder.upgrades}
            names={choices.builder_buildings}
            save={(upgrades) => set({ upgrades })}
          />
          <Laboratory
            upgrades={builder.upgrades}
            names={choices.builder_army}
            save={(upgrades) => set({ upgrades })}
          />
        </>
      )}
    </>
  );
}
