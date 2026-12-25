// What builders and the laboratory do, in either village.

import type { Choice, Keep, Upgrades as Settings, Walls } from "../generated";
import { useState } from "react";
import { Card, SwitchCard } from "../ui/card";
import { GroupRow, NumberField, OptionalNumberField, Row, Segments, Switch } from "../ui/controls";
import { RESOURCES } from "../ui/icon";
import { useLast } from "../ui/remember";
import { Names } from "./names";
import type { SectionProps } from "./sections";

type Props = {
  upgrades: Settings;
  names: string[];
  save: (next: Settings) => void;
};

const VILLAGES = [
  { value: "home", label: "Home village" },
  { value: "builder", label: "Builder Base" },
];

export function Upgrades(props: SectionProps) {
  const [chosen, setVillage] = useState<string | null>(null);
  const village = useLast("village of upgrades", chosen, "home");
  return (
    <>
      <div>
        <span className="inline-flex">
          <Segments label="Village" value={village} options={VILLAGES} onChange={setVillage} />
        </span>
      </div>
      {village === "home" ? <Home {...props} /> : <BuilderBase {...props} />}
    </>
  );
}

function Home({ config, choices, save }: SectionProps) {
  const { upgrades, equipment, pets, helpers, keep, capital } = config;
  const set = (next: Settings) => save({ upgrades: next });
  return (
    <>
      <Builders hall="Town Hall" upgrades={upgrades} names={choices.buildings} save={set} />
      <WallsCard walls={upgrades.walls} onChange={(walls) => set({ ...upgrades, walls })} />
      <Laboratory upgrades={upgrades} names={choices.army} save={set} />
      <Chosen
        title="Hero equipment"
        icon="Blacksmith"
        choice={equipment}
        names={choices.equipment}
        onChange={(next) => save({ equipment: next })}
      />
      <Chosen
        title="Pets"
        icon="Pet House"
        choice={pets}
        names={choices.pets}
        onChange={(next) => save({ pets: next })}
      />
      <SwitchCard
        title="Lab Assistant and Builder's Apprentice"
        icon="Helper Hut"
        on={helpers}
        onChange={(on) => save({ helpers: on })}
      />
      {(upgrades.buildings.on ||
        upgrades.walls.on ||
        upgrades.research.on ||
        pets.on ||
        capital.craft !== null) && <Kept keep={keep} onChange={(next) => save({ keep: next })} />}
    </>
  );
}

function BuilderBase({ config: { builder }, choices, save }: SectionProps) {
  const { upgrades, keep } = builder;
  const change = (next: Partial<typeof builder>) => save({ builder: { ...builder, ...next } });
  const set = (next: Settings) => change({ upgrades: next });
  // Without visits nothing is upgraded there.
  if (!builder.on) {
    return (
      <Card>
        <Row label="Play the Builder Base">
          <Switch checked={false} onChange={(on) => change({ on })} />
        </Row>
      </Card>
    );
  }
  return (
    <>
      <Builders
        hall="Builder Hall"
        upgrades={upgrades}
        names={choices.builder_buildings}
        save={set}
      />
      <WallsCard walls={upgrades.walls} onChange={(walls) => set({ ...upgrades, walls })} />
      <Laboratory upgrades={upgrades} names={choices.builder_army} save={set} />
      {(upgrades.buildings.on || upgrades.walls.on || upgrades.research.on) && (
        <Kept keep={keep} builder onChange={(next) => change({ keep: next })} />
      )}
    </>
  );
}

function Builders({ upgrades, names, save, hall }: Props & { hall: string }) {
  const set = (change: Partial<Settings>) => save({ ...upgrades, ...change });
  const { buildings } = upgrades;
  // Only what may be upgraded at all can come first.
  const others = names.filter((name) => name !== hall && (name !== "Wall" || upgrades.walls.on));
  const possible = upgrades.town_hall ? [hall, ...others] : others;
  return (
    <SwitchCard
      title={hall === "Town Hall" ? "Buildings and heroes" : "Buildings"}
      icon={hall}
      on={buildings.on}
      onChange={(on) => set({ buildings: { ...buildings, on } })}
    >
      <Row label="Place new buildings">
        <Switch
          checked={upgrades.new_buildings}
          onChange={(new_buildings) => set({ new_buildings })}
        />
      </Row>
      <Row label={`${hall}, including required walls`}>
        <Switch checked={upgrades.town_hall} onChange={(town_hall) => set({ town_hall })} />
      </Row>
      {hall === "Town Hall" && (
        <>
          <Row label="Heroes upgraded at once">
            <OptionalNumberField
              value={upgrades.heroes}
              min={1}
              max={6}
              empty="Any"
              onChange={(heroes) => set({ heroes })}
            />
          </Row>
          <Row label="Reserved builders">
            <NumberField
              value={upgrades.reserved}
              min={0}
              max={6}
              onChange={(reserved) => set({ reserved })}
            />
          </Row>
        </>
      )}
      <Names choice={buildings} names={possible} onChange={(next) => set({ buildings: next })} />
    </SwitchCard>
  );
}

/** What walls can be paid with. */
const PAID = [
  { value: "both", label: "Both", gold: true, elixir: true },
  { value: "gold", label: "Gold", gold: true, elixir: false },
  { value: "elixir", label: "Elixir", gold: false, elixir: true },
];

function WallsCard({ walls, onChange }: { walls: Walls; onChange: (walls: Walls) => void }) {
  const set = (change: Partial<Walls>) => onChange({ ...walls, ...change });
  const paid = PAID.find(({ gold, elixir }) => gold === walls.gold && elixir === walls.elixir);
  return (
    <SwitchCard title="Walls" icon="Wall" on={walls.on} onChange={(on) => set({ on })}>
      <GroupRow label="Pay with">
        <Segments
          label="Pay with"
          value={paid?.value ?? "both"}
          options={PAID}
          onChange={(value) => {
            const next = PAID.find((one) => one.value === value);
            if (next) set({ gold: next.gold, elixir: next.elixir });
          }}
        />
      </GroupRow>
      <Row label="Highest level">
        <OptionalNumberField
          value={walls.level}
          min={2}
          max={30}
          empty="Any"
          onChange={(level) => set({ level })}
        />
      </Row>
    </SwitchCard>
  );
}

function Laboratory({ upgrades, names, save }: Props) {
  return (
    <Chosen
      title="Laboratory"
      icon="Laboratory"
      choice={upgrades.research}
      names={names}
      onChange={(research) => save({ ...upgrades, research })}
    />
  );
}

/** A list of upgrades that has nothing else to set. */
function Chosen({
  title,
  icon,
  choice,
  names,
  onChange,
}: {
  title: string;
  icon: string;
  choice: Choice;
  names: string[];
  onChange: (choice: Choice) => void;
}) {
  return (
    <SwitchCard
      title={title}
      icon={icon}
      on={choice.on}
      onChange={(on) => onChange({ ...choice, on })}
    >
      <Names choice={choice} names={names} onChange={onChange} />
    </SwitchCard>
  );
}

const LOOT: { key: keyof Keep; name: string; max: number }[] = [
  { key: "gold", name: "Gold", max: 99_999_999 },
  { key: "elixir", name: "Elixir", max: 99_999_999 },
  { key: "dark_elixir", name: "Dark elixir", max: 999_999 },
];

function Kept({
  keep,
  builder = false,
  onChange,
}: {
  keep: Keep;
  /** There's no dark elixir in the Builder Base. */
  builder?: boolean;
  onChange: (keep: Keep) => void;
}) {
  return (
    <Card title="Keep in storage">
      {LOOT.filter(({ key }) => !builder || key !== "dark_elixir").map(({ key, name, max }) => (
        <Row
          key={key}
          label={name}
          icon={RESOURCES[builder && key !== "dark_elixir" ? (`builder_${key}` as const) : key]}
        >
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
