import { Card } from "../ui/card";
import { Row, Switch } from "../ui/controls";
import type { SectionProps } from "./sections";

export function Collect({ config: { collect }, save }: SectionProps) {
  return (
    <Card>
      <Row label="Mines, collectors and drills">
        <Switch checked={collect.on} onChange={(on) => save({ collect: { on } })} />
      </Row>
    </Card>
  );
}
