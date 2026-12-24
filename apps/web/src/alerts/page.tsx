import { Version } from "../ui/version";
import { Alerts } from "./alerts";

export function AlertsPage() {
  return (
    <div className="grid max-w-3xl gap-3">
      <Alerts />
      <Version />
    </div>
  );
}
