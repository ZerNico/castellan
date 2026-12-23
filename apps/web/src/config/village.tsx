// What's done in the village between attacks.

import { Card } from "../ui/card";
import { Row, Switch } from "../ui/controls";
import type { SectionProps } from "./sections";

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
