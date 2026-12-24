// What builders and the laboratory do, in either village.

import type { Keep, Upgrades as Settings } from "../generated";
import { Card, SwitchCard } from "../ui/card";
import { NumberField, Row, Switch } from "../ui/controls";
import { Names } from "./names";
import type { SectionProps } from "./sections";

type Props = {
  upgrades: Settings;
  names: string[];
  save: (next: Settings) => void;
};

export function Upgrades({ config: { upgrades }, choices, save }: SectionProps) {
  const set = (next: Settings) => save({ upgrades: next });
  return (
    <>
      <Builders hall="Town Hall" upgrades={upgrades} names={choices.buildings} save={set} />
      <Laboratory upgrades={upgrades} names={choices.army} save={set} />
      <SwitchCard
        title="Send the Lab Assistant and Builder's Apprentice to work"
        on={upgrades.helpers}
        onChange={(helpers) => set({ ...upgrades, helpers })}
      />
      {(upgrades.buildings.on || upgrades.research.on) && (
        <Kept keep={upgrades.keep} onChange={(keep) => set({ ...upgrades, keep })} />
      )}
    </>
  );
}

export function Builders({ upgrades, names, save, hall }: Props & { hall: string }) {
  const set = (change: Partial<Settings>) => save({ ...upgrades, ...change });
  const { buildings } = upgrades;
  return (
    <SwitchCard
      title="Upgrade buildings, traps and heroes"
      on={buildings.on}
      onChange={(on) => set({ buildings: { ...buildings, on } })}
    >
      <Row label="Place new buildings">
        <Switch
          checked={upgrades.new_buildings}
          onChange={(new_buildings) => set({ new_buildings })}
        />
      </Row>
      <Row label="Walls, when nothing else is left">
        <Switch checked={upgrades.walls} onChange={(walls) => set({ walls })} />
      </Row>
      <Row label={`${hall}, with all the walls it needs`}>
        <Switch checked={upgrades.town_hall} onChange={(town_hall) => set({ town_hall })} />
      </Row>
      <Names choice={buildings} names={names} onChange={(next) => set({ buildings: next })} />
    </SwitchCard>
  );
}

export function Laboratory({ upgrades, names, save }: Props) {
  const { research } = upgrades;
  const set = (next: typeof research) => save({ ...upgrades, research: next });
  return (
    <SwitchCard
      title="Upgrade in the laboratory"
      on={research.on}
      onChange={(on) => set({ ...research, on })}
    >
      <Names choice={research} names={names} onChange={set} />
    </SwitchCard>
  );
}

const LOOT: { key: keyof Keep; name: string; max: number }[] = [
  { key: "gold", name: "Gold", max: 99_999_999 },
  { key: "elixir", name: "Elixir", max: 99_999_999 },
  { key: "dark_elixir", name: "Dark elixir", max: 999_999 },
];

function Kept({ keep, onChange }: { keep: Keep; onChange: (keep: Keep) => void }) {
  return (
    <Card title="Always keep">
      {LOOT.map(({ key, name, max }) => (
        <Row key={key} label={name}>
          <NumberField
            value={keep[key]}
            min={0}
            max={max}
            onChange={(value) => onChange({ ...keep, [key]: value })}
          />
        </Row>
      ))}
    </Card>
  );
}
