import { deviceStatus } from "../device";
import type { Device } from "../generated";

/** What a device's bot does, or what's wrong. Always one line, so nothing moves when it changes. */
export function Status({ device }: { device: Device }) {
  const { problem } = device.bot;
  return (
    <p
      role={problem ? "alert" : undefined}
      title={problem ?? undefined}
      className={`truncate ${problem ? "text-danger" : "text-muted"}`}
    >
      {problem ?? deviceStatus(device)}
    </p>
  );
}
