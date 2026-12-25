import { Popover, PopoverContent, PopoverTrigger } from "@ui-sdk/react/popover";
import { TriangleAlertIcon } from "lucide-react";
import { deviceStatus } from "../device";
import type { Device } from "../generated";
import { floating } from "../ui/controls";

/** What a device's bot does, or what's wrong. Always one line, so nothing moves when it changes. All
 * of a long problem shows on a tap. */
export function Status({ device }: { device: Device }) {
  const { problem } = device.bot;
  if (!problem) return <p className="h-5 truncate text-muted">{deviceStatus(device)}</p>;
  return (
    <Popover>
      <PopoverTrigger className="flex h-5 max-w-full items-center gap-1.5 text-danger">
        <TriangleAlertIcon aria-hidden="true" className="size-4 shrink-0" />
        <span role="alert" className="truncate">
          {problem}
        </span>
      </PopoverTrigger>
      <PopoverContent className={`z-20 w-72 max-w-[calc(100vw-2rem)] break-words ${floating} p-3`}>
        {problem}
      </PopoverContent>
    </Popover>
  );
}
