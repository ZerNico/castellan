// What builders and the laboratory do.

import type { Upgrades as Settings } from "../generated";
import { Card } from "../ui/card";
import { Row, Switch } from "../ui/controls";
import { Names } from "./names";
import type { SectionProps } from "./sections";

export function Upgrades({ config: { upgrades }, choices, save }: SectionProps) {
  const set = (change: Partial<Settings>) => save({ upgrades: { ...upgrades, ...change } });
  const { buildings } = upgrades;
  return (
    <>
      <Card>
        <Row label="Upgrade buildings, traps and heroes">
          <Switch
            checked={buildings.on}
            onChange={(on) => set({ buildings: { ...buildings, on } })}
          />
        </Row>
        <Row label="Place new buildings, not walls">
          <Switch
            checked={upgrades.new_buildings}
            onChange={(new_buildings) => set({ new_buildings })}
          />
        </Row>
        <Row label="Walls, when nothing else is left">
          <Switch checked={upgrades.walls} onChange={(walls) => set({ walls })} />
        </Row>
        <Row label="Town Hall">
          <Switch checked={upgrades.town_hall} onChange={(town_hall) => set({ town_hall })} />
        </Row>
      </Card>
      <Names
        choice={buildings}
        names={choices.buildings}
        onChange={(next) => set({ buildings: next })}
      />
    </>
  );
}

export function Research({ config: { upgrades }, choices, save }: SectionProps) {
  const { research } = upgrades;
  const set = (next: typeof research) => save({ upgrades: { ...upgrades, research: next } });
  return (
    <>
      <Card>
        <Row label="Upgrade troops, spells and sieges">
          <Switch checked={research.on} onChange={(on) => set({ ...research, on })} />
        </Row>
      </Card>
      <Names choice={research} names={choices.army} onChange={set} />
    </>
  );
}
