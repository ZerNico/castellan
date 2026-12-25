// The first thing someone new sees: the emulators on this computer, to start with one of them.

import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { MonitorIcon, SmartphoneIcon } from "lucide-react";
import { listEmulatorsOptions } from "../generated/@tanstack/react-query.gen";
import { Empty } from "../ui/empty";
import { Option } from "../ui/option";
import { Waiting } from "../ui/waiting";
import { titleOf } from "./emulators";

export function Welcome() {
  const navigate = useNavigate();
  const { data: emulators = [], isPending } = useQuery(listEmulatorsOptions());
  // All at once, so nothing moves.
  if (isPending) return <Waiting />;
  const add = (emulator?: string) =>
    void navigate({ to: "/accounts", search: { add: true, ...(emulator && { emulator }) } });
  const found = emulators.toSorted((a, b) => Number(b.running) - Number(a.running));
  return (
    <Empty
      picture={<img src="/icon.svg" alt="" className="size-16" />}
      title="Welcome to Castellan"
      about={
        found.length ? "Choose where Clash of Clans runs" : "Add the device Clash of Clans runs on"
      }
    >
      <div className="grid w-full gap-2.5">
        {found.map((emulator) => (
          <Option
            key={emulator.id}
            Icon={MonitorIcon}
            title={titleOf(emulator)}
            about={emulator.running ? "Running" : "Off"}
            onClick={() => add(emulator.id)}
          />
        ))}
        <Option
          Icon={SmartphoneIcon}
          title={found.length ? "Another device" : "Add a device"}
          about="Phone, tablet or emulator"
          onClick={() => add()}
        />
      </div>
    </Empty>
  );
}
