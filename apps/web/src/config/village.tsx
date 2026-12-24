// What's done in the village between attacks.

import { Card } from "../ui/card";
import { NumberField, Row, Switch } from "../ui/controls";
import { useLast } from "../ui/remember";
import type { SectionProps } from "./sections";

/** Below how much the treasury is emptied, if it's switched on again. */
const HALF = 50;

export function Village({ config: { collect, obstacles }, save }: SectionProps) {
  const below = useLast(collect.treasury, HALF);
  return (
    <>
      <Card title="Collect">
        <Row label="Mines, collectors, drills and the loot cart">
          <Switch checked={collect.on} onChange={(on) => save({ collect: { ...collect, on } })} />
        </Row>
        <Row label="Free gifts in the shop">
          <Switch
            checked={collect.gifts}
            onChange={(gifts) => save({ collect: { ...collect, gifts } })}
          />
        </Row>
        <Row label="Rewards for achievements and challenges">
          <Switch
            checked={collect.rewards}
            onChange={(rewards) => save({ collect: { ...collect, rewards } })}
          />
        </Row>
        {collect.rewards && (
          <Row label="Sell what has no room for gems">
            <Switch
              checked={collect.sell_extras}
              onChange={(sell_extras) => save({ collect: { ...collect, sell_extras } })}
            />
          </Row>
        )}
        <Row label="Treasury">
          <Switch
            checked={collect.treasury !== null}
            onChange={(on) => save({ collect: { ...collect, treasury: on ? below : null } })}
          />
        </Row>
        {collect.treasury !== null && (
          <Row label="Once storages are below, in percent">
            <NumberField
              value={collect.treasury}
              min={1}
              max={100}
              onChange={(treasury) => save({ collect: { ...collect, treasury } })}
            />
          </Row>
        )}
      </Card>
      <Card title="Obstacles">
        <Row label="Remove trees and stones, never event ones">
          <Switch
            checked={obstacles.on}
            onChange={(on) => save({ obstacles: { ...obstacles, on } })}
          />
        </Row>
      </Card>
    </>
  );
}
