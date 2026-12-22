import type { Farming } from "../generated";
import { Card } from "../ui/card";
import { NumberField, Row, Switch } from "../ui/controls";
import { DeployOrder } from "./deploy-order";
import type { SectionProps } from "./sections";

/** When heroes use their abilities, if it's switched on again. */
const ABILITIES = 15;

export function Deploying({ config: { farming }, choices, save }: SectionProps) {
  const set = (change: Partial<Farming>) => save({ farming: { ...farming, ...change } });
  return (
    <>
      <Card>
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
            checked={farming.abilities !== null}
            onChange={(on) => set({ abilities: on ? ABILITIES : null })}
          />
        </Row>
        {farming.abilities !== null && (
          <Row label="Seconds until then">
            <NumberField
              value={farming.abilities}
              min={0}
              max={180}
              onChange={(abilities) => set({ abilities })}
            />
          </Row>
        )}
      </Card>
    </>
  );
}
