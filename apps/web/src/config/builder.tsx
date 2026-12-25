// The Builder Base: visits, battles and upgrades there.

import type { Builder as Settings } from "../generated";
import { SwitchCard } from "../ui/card";
import { NumberField, Row, Switch } from "../ui/controls";
import { PlayedBy } from "./played-by";
import type { SectionProps } from "./sections";
import { Builders, Laboratory, WallsCard } from "./upgrades";

export function Builder({ config: { builder }, choices, save }: SectionProps) {
  const set = (change: Partial<Settings>) => save({ builder: { ...builder, ...change } });
  return (
    <>
      <SwitchCard title="Play the Builder Base" on={builder.on} onChange={(on) => set({ on })}>
        <Row label="Hours between visits">
          <NumberField
            value={builder.every}
            min={1}
            max={48}
            onChange={(every) => set({ every })}
          />
        </Row>
        <Row label="Attack until star bonus">
          <Switch checked={builder.star_bonus} onChange={(star_bonus) => set({ star_bonus })} />
        </Row>
        {!builder.star_bonus && (
          <Row label="Attacks per visit">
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
        <Row label="Collect resources and elixir cart">
          <Switch checked={builder.collect} onChange={(collect) => set({ collect })} />
        </Row>
        <Row label="Use free Clock Tower boost">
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
          <WallsCard
            walls={builder.upgrades.walls}
            onChange={(walls) => set({ upgrades: { ...builder.upgrades, walls } })}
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
