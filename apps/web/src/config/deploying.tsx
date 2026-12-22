import { Card } from "../ui/card";
import { DeployOrder } from "./deploy-order";
import type { SectionProps } from "./sections";

export function Deploying({ config: { farming }, choices, save }: SectionProps) {
  return (
    <Card>
      <DeployOrder
        order={farming.order}
        units={choices.units}
        onChange={(order) => save({ farming: { ...farming, order } })}
      />
    </Card>
  );
}
