// What builders and the laboratory do, in either village.

import type { Choice, Keep, Upgrades as Settings, Walls } from "../generated";
import { Card, SwitchCard } from "../ui/card";
import { GroupRow, NumberField, Row, Segments, Switch } from "../ui/controls";
import { RESOURCES } from "../ui/icon";
import { useLast } from "../ui/remember";
import { Names } from "./names";
import type { SectionProps } from "./sections";

/** Where walls end if that's switched on. */
const LEVEL = 10;

type Props = {
  upgrades: Settings;
  names: string[];
  save: (next: Settings) => void;
};

export function Upgrades({ config, choices, save }: SectionProps) {
  const { upgrades, equipment, pets, helpers, keep } = config;
  const set = (next: Settings) => save({ upgrades: next });
  return (
    <>
      <Builders hall="Town Hall" upgrades={upgrades} names={choices.buildings} save={set} />
      <Laboratory upgrades={upgrades} names={choices.army} save={set} />
      <Chosen
        title="Upgrade hero equipment"
        choice={equipment}
        names={choices.equipment}
        onChange={(next) => save({ equipment: next })}
      />
      <Chosen
        title="Upgrade pets"
        choice={pets}
        names={choices.pets}
        onChange={(next) => save({ pets: next })}
      />
      <SwitchCard
        title="Use the Lab Assistant and Builder's Apprentice"
        on={helpers}
        onChange={(on) => save({ helpers: on })}
      />
      {(upgrades.buildings.on || upgrades.research.on || pets.on) && (
        <Kept keep={keep} onChange={(next) => save({ keep: next })} />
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
      <Row label={`${hall}, with all the walls it needs`}>
        <Switch checked={upgrades.town_hall} onChange={(town_hall) => set({ town_hall })} />
      </Row>
      <WallRows walls={upgrades.walls} onChange={(walls) => set({ walls })} />
      <Names choice={buildings} names={names} onChange={(next) => set({ buildings: next })} />
    </SwitchCard>
  );
}

/** What walls can be paid with. */
const PAID = [
  { value: "both", label: "Both", gold: true, elixir: true },
  { value: "gold", label: "Gold", gold: true, elixir: false },
  { value: "elixir", label: "Elixir", gold: false, elixir: true },
];

function WallRows({ walls, onChange }: { walls: Walls; onChange: (walls: Walls) => void }) {
  const set = (change: Partial<Walls>) => onChange({ ...walls, ...change });
  const level = useLast(walls.level, LEVEL);
  const paid = PAID.find(({ gold, elixir }) => gold === walls.gold && elixir === walls.elixir);
  return (
    <>
      <Row label="Walls, when nothing else is left">
        <Switch checked={walls.on} onChange={(on) => set({ on })} />
      </Row>
      {walls.on && (
        <>
          <GroupRow label="Pay walls with">
            <Segments
              label="Pay walls with"
              value={paid?.value ?? "both"}
              options={PAID}
              onChange={(value) => {
                const next = PAID.find((one) => one.value === value);
                if (next) set({ gold: next.gold, elixir: next.elixir });
              }}
            />
          </GroupRow>
          <Row label="Stop walls at a level">
            <Switch
              checked={walls.level !== null}
              onChange={(on) => set({ level: on ? level : null })}
            />
          </Row>
          {walls.level !== null && (
            <Row label="Highest wall level">
              <NumberField
                value={walls.level}
                min={2}
                max={30}
                onChange={(next) => set({ level: next })}
              />
            </Row>
          )}
        </>
      )}
    </>
  );
}

export function Laboratory({ upgrades, names, save }: Props) {
  return (
    <Chosen
      title="Upgrade in the laboratory"
      choice={upgrades.research}
      names={names}
      onChange={(research) => save({ ...upgrades, research })}
    />
  );
}

/** A list of upgrades that has nothing else to set. */
function Chosen({
  title,
  choice,
  names,
  onChange,
}: {
  title: string;
  choice: Choice;
  names: string[];
  onChange: (choice: Choice) => void;
}) {
  return (
    <SwitchCard title={title} on={choice.on} onChange={(on) => onChange({ ...choice, on })}>
      <Names choice={choice} names={names} onChange={onChange} />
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
    <Card title="Keep at least, when upgrading">
      {LOOT.map(({ key, name, max }) => (
        <Row key={key} label={name} icon={RESOURCES[key]}>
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
