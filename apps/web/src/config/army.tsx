// The army: which one, and how it's used.

import type { Farming, Give } from "../generated";
import { Card, SwitchCard } from "../ui/card";
import { Choice, NumberField, Row, Switch, TextField } from "../ui/controls";
import { useLast } from "../ui/remember";
import { FirstUnits } from "./first-units";
import type { SectionProps } from "./sections";

/** Below which health heroes use their abilities, if it's switched on again. */
const HEALTH = 50;

/** The game allows two at a time. */
const SUPERS = 2;

const GIVE: { value: Give; label: string }[] = [
  { value: "nothing", label: "Off" },
  { value: "everything", label: "Everything asked for" },
  { value: "only", label: "Only these" },
  { value: "except", label: "All except these" },
];

export function Army({ config: { farming, super_troops: supers }, choices, save }: SectionProps) {
  const set = (change: Partial<Farming>) => save({ farming: { ...farming, ...change } });
  const { donate } = farming;
  const army = useLast(farming.army, 1);
  const health = useLast(farming.ability_health, HEALTH);
  return (
    <>
      <SwitchCard
        title="Load a recipe saved in the game"
        on={farming.army !== null}
        onChange={(on) => set({ army: on ? army : null })}
      >
        <Row label="Which one, from the top">
          <NumberField value={army} min={1} max={40} onChange={(next) => set({ army: next })} />
        </Row>
      </SwitchCard>
      <Card title="Keep super troops active">
        <FirstUnits
          label="Super troops"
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
      <Card title="Clan">
        <Row label="Ask the clan for troops">
          <Switch checked={farming.request} onChange={(request) => set({ request })} />
        </Row>
        {farming.request && (
          <Row label="Text">
            <TextField
              value={farming.request_text}
              ifEmpty="As in the game"
              maxLength={100}
              onChange={(request_text) => set({ request_text })}
            />
          </Row>
        )}
        <Row label="Take on Clan Games challenges">
          <Switch checked={farming.clan_games} onChange={(clan_games) => set({ clan_games })} />
        </Row>
        <Row label="Donate">
          <Choice
            value={donate.give}
            options={GIVE}
            onChange={(give) => set({ donate: { ...donate, give: give as Give } })}
          />
        </Row>
        {(donate.give === "only" || donate.give === "except") && (
          <FirstUnits
            label={donate.give === "only" ? "Only donate" : "Never donate"}
            first={donate.units}
            units={choices.units}
            onChange={(units) => set({ donate: { ...donate, units } })}
          />
        )}
      </Card>
      <Card title="Place first">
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
          <Row label="Find every unit for them">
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
          <Row label="Below this health, in percent">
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
