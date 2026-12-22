import { Card } from "../ui/card";
import { Row, Switch } from "../ui/controls";
import type { SectionProps } from "./sections";

export function Obstacles({ config: { obstacles }, save }: SectionProps) {
  return (
    <Card>
      <Row label="Remove trees and stones, never event ones">
        <Switch checked={obstacles.on} onChange={(on) => save({ obstacles: { on } })} />
      </Row>
    </Card>
  );
}
