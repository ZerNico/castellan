// Who plays the attacks: the bot or a script. Only shown if there's a script to choose.

import type { Village } from "../generated";
import { useSettings } from "../settings";
import { Choice, Row } from "../ui/controls";

/** Without a script it's the bot. */
const BOT = "";

export function PlayedBy({
  village,
  script,
  none = "None",
  onChange,
}: {
  village: Village;
  script: string | null;
  /** What it says without one. */
  none?: string;
  onChange: (script: string | null) => void;
}) {
  const { settings } = useSettings();
  const scripts = settings?.scripts.filter((one) => one.village === village) ?? [];
  if (scripts.length === 0) return null;
  return (
    <Row label="Script">
      <Choice
        value={script ?? BOT}
        options={[
          { value: BOT, label: none },
          ...scripts.map(({ id, name }) => ({ value: id, label: name })),
        ]}
        onChange={(next) => onChange(next || null)}
      />
    </Row>
  );
}
