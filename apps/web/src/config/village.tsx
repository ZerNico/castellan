// What's done in the village between attacks.

import { Card } from "../ui/card";
import { NumberField, Row, Switch } from "../ui/controls";
import type { SectionProps } from "./sections";

/** Below how much the treasury is emptied, if it's switched on again. */
const HALF = 50;

export function Village({ config: { collect, obstacles }, save }: SectionProps) {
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
        <Row label="Rewards for achievements">
          <Switch
            checked={collect.achievements}
            onChange={(achievements) => save({ collect: { ...collect, achievements } })}
          />
        </Row>
        <Row label="Treasury">
          <Switch
            checked={collect.treasury !== null}
            onChange={(on) => save({ collect: { ...collect, treasury: on ? HALF : null } })}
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
      <Card title="Clean up">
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
