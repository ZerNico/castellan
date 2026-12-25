// The Builder Base: visits and battles there. Its upgrades are with those of the home village.

import type { BuilderArmy as Army, Builder as Settings } from "../generated";
import { Card, SwitchCard } from "../ui/card";
import { Choice, NumberField, Row, Switch } from "../ui/controls";
import { useLastSetting } from "../ui/remember";
import { BuilderArmy } from "./builder-army";
import { PlayedBy } from "./played-by";
import type { SectionProps } from "./sections";

const ARMIES = [
  { value: "current", label: "Current army" },
  { value: "custom", label: "Custom army" },
];
/** Everyone has them from the start. */
const START: Army = { hero: "BB Battle Machine", troops: ["BB Raged Barbarian"] };

export function Builder({ config: { builder }, choices, save }: SectionProps) {
  const set = (change: Partial<Settings>) => save({ builder: { ...builder, ...change } });
  const army = useLastSetting<Army>("builder army", builder.army, START);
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
        <Card title="Army">
          <Row label="Attack with">
            <Choice
              value={builder.army ? "custom" : "current"}
              options={ARMIES}
              onChange={(kind) => set({ army: kind === "custom" ? army : null })}
            />
          </Row>
          {builder.army && (
            <BuilderArmy
              army={builder.army}
              heroes={choices.builder_heroes}
              units={choices.builder_troops}
              onChange={(next) => set({ army: next })}
            />
          )}
        </Card>
      )}
    </>
  );
}
