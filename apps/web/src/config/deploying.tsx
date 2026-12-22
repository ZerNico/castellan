import type { Farming } from "../generated";
import { Card } from "../ui/card";
import { NumberField, Row, Switch } from "../ui/controls";
import { DeployOrder } from "./deploy-order";
import type { SectionProps } from "./sections";

/** Below which health heroes use their abilities, if it's switched on again. */
const HEALTH = 50;

export function Deploying({ config: { farming }, choices, save }: SectionProps) {
  const set = (change: Partial<Farming>) => save({ farming: { ...farming, ...change } });
  return (
    <>
      <Card title="Army">
        <Row label="Load a saved recipe">
          <Switch checked={farming.army !== null} onChange={(on) => set({ army: on ? 1 : null })} />
        </Row>
        {farming.army !== null && (
          <Row label="Which one, from the top">
            <NumberField value={farming.army} min={1} max={40} onChange={(army) => set({ army })} />
          </Row>
        )}
      </Card>
      <Card title="Deploy order">
        <DeployOrder
          order={farming.order}
          units={choices.units}
          onChange={(order) => set({ order })}
        />
      </Card>
      <Card title="After that">
        <Row label="Cast spells">
          <Switch checked={farming.spells} onChange={(spells) => set({ spells })} />
        </Row>
        <Row label="Use hero abilities">
          <Switch
            checked={farming.ability_health !== null}
            onChange={(on) => set({ ability_health: on ? HEALTH : null })}
          />
        </Row>
        {farming.ability_health !== null && (
          <Row label="Below this health in percent">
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
