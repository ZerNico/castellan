// What builders and the laboratory do, in both villages.

import type { Upgrades as Settings } from "../generated";
import { Card } from "../ui/card";
import { Row, Switch } from "../ui/controls";
import { Names } from "./names";
import type { SectionProps } from "./sections";

type Props = {
  upgrades: Settings;
  names: string[];
  save: (next: Settings) => void;
};

function BuildingUpgrades({ upgrades, names, save, hall }: Props & { hall: string }) {
  const set = (change: Partial<Settings>) => save({ ...upgrades, ...change });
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
        <Row label={hall}>
          <Switch checked={upgrades.town_hall} onChange={(town_hall) => set({ town_hall })} />
        </Row>
      </Card>
      <Names choice={buildings} names={names} onChange={(next) => set({ buildings: next })} />
    </>
  );
}

function ArmyUpgrades({ upgrades, names, save, label }: Props & { label: string }) {
  const { research } = upgrades;
  const set = (next: typeof research) => save({ ...upgrades, research: next });
  return (
    <>
      <Card>
        <Row label={label}>
          <Switch checked={research.on} onChange={(on) => set({ ...research, on })} />
        </Row>
      </Card>
      <Names choice={research} names={names} onChange={set} />
    </>
  );
}

export function Upgrades({ config: { upgrades }, choices, save }: SectionProps) {
  return (
    <BuildingUpgrades
      hall="Town Hall"
      upgrades={upgrades}
      names={choices.buildings}
      save={(next) => save({ upgrades: next })}
    />
  );
}

export function Research({ config: { upgrades }, choices, save }: SectionProps) {
  return (
    <ArmyUpgrades
      label="Upgrade troops, spells and sieges"
      upgrades={upgrades}
      names={choices.army}
      save={(next) => save({ upgrades: next })}
    />
  );
}

export function BuilderUpgrades({ config: { builder }, choices, save }: SectionProps) {
  return (
    <BuildingUpgrades
      hall="Builder Hall"
      upgrades={builder.upgrades}
      names={choices.builder_buildings}
      save={(upgrades) => save({ builder: { ...builder, upgrades } })}
    />
  );
}

export function BuilderResearch({ config: { builder }, choices, save }: SectionProps) {
  return (
    <ArmyUpgrades
      label="Upgrade troops"
      upgrades={builder.upgrades}
      names={choices.builder_army}
      save={(upgrades) => save({ builder: { ...builder, upgrades } })}
    />
  );
}
