import { Alerts } from "./alerts";
import { Backup } from "./backup";

export function GeneralPage() {
  return (
    <div className="grid max-w-3xl gap-3">
      <Alerts />
      <Backup />
    </div>
  );
}
