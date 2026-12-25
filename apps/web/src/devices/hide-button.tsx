import { AppWindowIcon } from "lucide-react";
import { useSettings } from "../settings";
import { Button } from "../ui/button";
import { useEmulators } from "./emulators";

/** Hides or shows the emulator's own window, which also counts for the next time it starts. */
export function HideButton({ serial }: { serial: string }) {
  const { setupOf, saveDevice } = useSettings();
  const canHide = useEmulators().some((one) => one.device === serial && one.can_hide);
  if (!canHide) return null;
  const hidden = setupOf(serial).hide_emulator;
  const label = hidden ? "Show emulator" : "Hide emulator";
  return (
    <Button
      aria-label={label}
      title={label}
      onClick={() => saveDevice(serial, { hide_emulator: !hidden })}
    >
      <AppWindowIcon aria-hidden="true" />
      <span className="max-lg:hidden">{label}</span>
    </Button>
  );
}
