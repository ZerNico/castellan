// The army: which one, and how it's used.

import type { Army as ArmyChoice, Farming } from "../generated";
import { Card } from "../ui/card";
import { Choice, NumberField, Row, Switch } from "../ui/controls";
import { useLast } from "../ui/remember";
import { ArmyEditor } from "./army-editor";
import { FirstUnits } from "./first-units";
import type { SectionProps } from "./sections";

/** Below which health heroes use their abilities, if it's switched on again. */
const HEALTH = 50;

/** The game allows two at a time. */
const SUPERS = 2;

type Of<Kind> = Extract<ArmyChoice, { kind: Kind }>;

const ARMIES: { value: ArmyChoice["kind"]; label: string }[] = [
  { value: "current", label: "As set in the game" },
  { value: "link", label: "Put together here" },
  { value: "recipe", label: "A saved recipe" },
];
/** Some Barbarians and Archers, which everyone has. */
const START = "u10x0-10x1";

export function Army({ config: { farming, super_troops: supers }, choices, save }: SectionProps) {
  const set = (change: Partial<Farming>) => save({ farming: { ...farming, ...change } });
  const { army } = farming;
  const recipe = useLast<Of<"recipe">>(army.kind === "recipe" ? army : null, {
    kind: "recipe",
    place: 1,
  });
  const link = useLast<Of<"link">>(army.kind === "link" ? army : null, {
    kind: "link",
    code: START,
  });
  const health = useLast(farming.ability_health, HEALTH);
  return (
    <>
      <Card>
        <Row label="Attack with">
          <Choice
            value={army.kind}
            options={ARMIES}
            onChange={(kind) =>
              set({
                army: kind === "link" ? link : kind === "recipe" ? recipe : { kind: "current" },
              })
            }
          />
        </Row>
        {army.kind === "recipe" && (
          <Row label="Which one, from the top">
            <NumberField
              value={army.place}
              min={1}
              max={40}
              onChange={(place) => set({ army: { kind: "recipe", place } })}
            />
          </Row>
        )}
        {army.kind === "link" && (
          <ArmyEditor
            code={army.code}
            parts={choices.parts}
            onChange={(code) => set({ army: { kind: "link", code } })}
          />
        )}
      </Card>
      <Card title="Keep super troops active">
        <FirstUnits
          label="Super troops"
          add="Add a super troop"
          first={supers.active}
          units={
            supers.active.length < SUPERS
              ? choices.units.filter(({ name }) => choices.super_troops.includes(name))
              : []
          }
          onChange={(active) => save({ super_troops: { ...supers, active } })}
        />
        {supers.active.length > 0 && (
          <Row label="Dark elixir to keep">
            <NumberField
              value={supers.keep}
              min={0}
              max={1_000_000}
              onChange={(keep) => save({ super_troops: { ...supers, keep } })}
            />
          </Row>
        )}
      </Card>
      <Card title="Deploy first, in this order">
        <FirstUnits
          first={farming.first}
          units={choices.units}
          onChange={(first) => set({ first })}
        />
      </Card>
      <Card title="Spells and heroes">
        <Row label="Cast spells">
          <Switch checked={farming.spells} onChange={(spells) => set({ spells })} />
        </Row>
        {farming.spells && (
          <Row label="Aim spells with the unit detection, uses more CPU">
            <Switch checked={farming.find_units} onChange={(find_units) => set({ find_units })} />
          </Row>
        )}
        <Row label="Use hero abilities">
          <Switch
            checked={farming.ability_health !== null}
            onChange={(on) => set({ ability_health: on ? health : null })}
          />
        </Row>
        {farming.ability_health !== null && (
          <Row label="Once their health is below, in percent">
            <NumberField
              value={farming.ability_health}
              min={1}
              max={100}
              onChange={(ability_health) => set({ ability_health })}
            />
          </Row>
        )}
      </Card>
    </>
  );
}
