// Adds a device, one question at a time: where it is, which one, whether it can be played, and
// who plays.

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Dialog, DialogContent, DialogTitle } from "@ui-sdk/react/dialog";
import { MonitorIcon, SmartphoneIcon, WifiIcon } from "lucide-react";
import { type ComponentType, type FormEvent, type ReactNode, useState } from "react";
import { Twin } from "../accounts/twin";
import { useDevice, useNames } from "../device";
import type { EmulatorInfo } from "../generated";
import {
  connect,
  findDevices,
  listEmulators,
  setUpEmulator,
  startEmulator,
  stopEmulator,
} from "../generated";
import {
  devicesOptions,
  listEmulatorsOptions,
  startMutation,
} from "../generated/@tanstack/react-query.gen";
import { useSettings } from "../settings";
import { Button } from "../ui/button";
import { Row, Switch, TextField, field } from "../ui/controls";
import { AccountName, useAccountLabel } from "../ui/account";
import { Problem } from "../ui/problem";
import { largeClass } from "../ui/window";
import { useEmulators } from "./emulators";
import { useFindAccounts } from "./find-accounts";
import { Ready } from "./ready";

/** Where the server runs, which finds emulators and phones. The browser can be elsewhere. */
const HOST = ["localhost", "127.0.0.1", "[::1]", "tauri.localhost"].includes(location.hostname)
  ? "this computer"
  : "the server";

type Where = "emulator" | "phone" | "address";

/** What was chosen. An emulator only has a serial once it runs. */
type Target = { emulator: string; restart?: true } | { serial: string } | { address: string };

const STEPS = ["Add a device", "Choose a device", "Setup", "Accounts"];

const HELP = "https://github.com/byzeni/castellan/blob/main/docs/emulators.md";

/** Gets a device to where adb knows it, and tells its serial. */
async function reach(target: Target): Promise<string> {
  const throwOnError = true;
  if ("serial" in target) return target.serial;
  if ("address" in target) {
    const address = target.address.trim();
    await connect({ body: { address }, throwOnError });
    return address;
  }
  const path = { id: target.emulator };
  const now = async () => {
    const { data } = await listEmulators({ throwOnError });
    return data.find(({ id }) => id === target.emulator);
  };
  const before = await now();
  if (before?.running && target.restart) await stopEmulator({ path, throwOnError });
  if (before?.running && !target.restart) {
    if (!before.device) await findDevices({ throwOnError });
  } else {
    if (before?.can_set_up) await setUpEmulator({ path, throwOnError });
    await startEmulator({ path, throwOnError });
  }
  const serial = (await now())?.device;
  if (serial) return serial;
  throw new Error("ADB is off in this emulator");
}

export function Wizard({ onClose }: { onClose: () => void }) {
  const queries = useQueryClient();
  const [step, setStep] = useState(0);
  const [where, setWhere] = useState<Where>("emulator");
  const [target, setTarget] = useState<Target | null>(null);
  const [ready, setReady] = useState(false);
  const { setupOf, addDevice, saveDevice } = useSettings();
  const emulators = useEmulators();
  const nameOf = useNames();
  const reaching = useMutation({
    mutationFn: reach,
    onSettled: () =>
      Promise.all([
        queries.invalidateQueries({ queryKey: devicesOptions().queryKey }),
        queries.invalidateQueries({ queryKey: listEmulatorsOptions().queryKey }),
      ]),
  });
  const serial = reaching.data;
  // One that runs has to be closed to be set up, which the user may not want right now.
  const restart =
    target && "emulator" in target && !target.restart
      ? emulators.find(
          (one) => one.id === target.emulator && one.running && one.can_stop && one.can_set_up,
        )
      : undefined;
  const retry = () => {
    if (restart) prepare({ emulator: restart.id, restart: true });
    else if (target) reaching.mutate(target);
  };
  const back = () => {
    reaching.reset();
    setReady(false);
    setStep(step - 1);
  };
  const prepare = (chosen: Target) => {
    setTarget(chosen);
    setReady(false);
    setStep(2);
    reaching.mutate(chosen);
  };
  /** From here on it's one of the user's devices. */
  const finish = () => {
    if (!serial) return;
    const emulator = emulators.find((one) => one.device === serial);
    // The brand says more than what most emulators claim to be.
    const name = emulator && !emulator.id.startsWith("own ") ? titleOf(emulator) : nameOf(serial);
    addDevice(serial);
    saveDevice(serial, { name: setupOf(serial).name ?? name });
    setStep(3);
  };
  return (
    <Dialog open onOpenChange={(next) => !next && onClose()}>
      <DialogContent className={largeClass}>
        <div aria-hidden="true" className="mb-4 flex shrink-0 gap-1.5">
          {STEPS.map((name, i) => (
            <span
              key={name}
              className={`h-1 flex-1 rounded-full ${i <= step ? "bg-accent" : "bg-line"}`}
            />
          ))}
        </div>
        <DialogTitle className="mb-3 text-lg font-semibold">{STEPS[step]}</DialogTitle>
        {step === 0 && (
          <WhereStep
            onClose={onClose}
            onChoose={(next) => {
              setWhere(next);
              setStep(1);
            }}
          />
        )}
        {step === 1 && where === "emulator" && <EmulatorStep onBack={back} onChoose={prepare} />}
        {step === 1 && where === "phone" && <PhoneStep onBack={back} onChoose={prepare} />}
        {step === 1 && where === "address" && <AddressStep onBack={back} onChoose={prepare} />}
        {step === 2 && (
          <>
            <Ready
              serial={serial}
              error={reaching.error}
              retry={restart ? "Set up and restart it" : "Try again"}
              onRetry={retry}
              onReady={setReady}
            />
            <Foot>
              <Button onClick={back}>Back</Button>
              <Button variant="primary" disabled={!ready} onClick={finish}>
                Next
              </Button>
            </Foot>
          </>
        )}
        {step === 3 && serial && <WhoStep serial={serial} onClose={onClose} />}
      </DialogContent>
    </Dialog>
  );
}

/** What the user called it, with the brand if that doesn't say it already. */
const titleOf = ({ brand, title }: EmulatorInfo) =>
  title.toLowerCase().includes(brand.split(" ")[0]!.toLowerCase()) ? title : `${brand} ${title}`;

function Foot({ children }: { children: ReactNode }) {
  return <div className="mt-5 flex shrink-0 justify-between gap-2">{children}</div>;
}

function Option({
  Icon,
  title,
  about,
  disabled = false,
  onClick,
}: {
  Icon?: ComponentType<{ className?: string }>;
  title: string;
  about?: string | undefined;
  disabled?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={onClick}
      className="flex min-h-14 w-full items-center gap-3 rounded-xl border border-line px-3.5 py-2.5 text-left enabled:hover:border-accent enabled:hover:bg-tint disabled:opacity-60"
    >
      {Icon && <Icon className="size-5 shrink-0 text-muted" />}
      <span className="min-w-0 flex-1">
        <span className="block truncate font-semibold">{title}</span>
        {about && <span className="block truncate text-muted">{about}</span>}
      </span>
    </button>
  );
}

function WhereStep({
  onClose,
  onChoose,
}: {
  onClose: () => void;
  onChoose: (where: Where) => void;
}) {
  return (
    <>
      <div className="grid gap-2.5">
        <Option
          Icon={MonitorIcon}
          title={`Emulator on ${HOST}`}
          about="BlueStacks, MuMu, LDPlayer and others"
          onClick={() => onChoose("emulator")}
        />
        <Option
          Icon={SmartphoneIcon}
          title="Phone or tablet"
          about="USB or already connected"
          onClick={() => onChoose("phone")}
        />
        <Option
          Icon={WifiIcon}
          title="Other device"
          about="Connect by IP address"
          onClick={() => onChoose("address")}
        />
      </div>
      <Foot>
        <Button onClick={onClose}>Cancel</Button>
      </Foot>
    </>
  );
}

type StepProps = { onBack: () => void; onChoose: (target: Target) => void };

function EmulatorStep({ onBack, onChoose }: StepProps) {
  const queries = useQueryClient();
  const { settings } = useSettings();
  const { data: emulators, error, isFetching } = useQuery(listEmulatorsOptions());
  const added = ({ device }: EmulatorInfo) => !!device && !!settings?.devices[device];
  return (
    <>
      <div className="grid gap-2.5">
        {emulators?.map((emulator) => (
          <Option
            key={emulator.id}
            title={emulator.title}
            about={`${emulator.brand}, ${added(emulator) ? "added already" : emulator.running ? "running" : "off"}`}
            disabled={added(emulator)}
            onClick={() => onChoose({ emulator: emulator.id })}
          />
        ))}
        {emulators?.length === 0 && (
          <p>
            None found on {HOST}.{" "}
            <a href={HELP} target="_blank" rel="noreferrer" className="text-accent-deep underline">
              Which ones work
            </a>
          </p>
        )}
        <Problem error={error} />
      </div>
      <Foot>
        <Button onClick={onBack}>Back</Button>
        <Button
          onClick={() => queries.invalidateQueries({ queryKey: listEmulatorsOptions().queryKey })}
        >
          {isFetching ? "Looking" : "Look again"}
        </Button>
      </Foot>
    </>
  );
}

const whyNot = (status: string) =>
  status === "unauthorized" ? "Allow USB debugging on the phone" : "Doesn't answer";

function PhoneStep({ onBack, onChoose }: StepProps) {
  const { all, devices } = useDevice();
  const emulators = useEmulators();
  const nameOf = useNames();
  // It shows up as soon as it's plugged in.
  useQuery({ ...devicesOptions(), refetchInterval: 2000 });
  const others = all.filter(
    (device) => !devices.includes(device) && !emulators.some((one) => one.device === device.serial),
  );
  return (
    <>
      <div className="grid gap-2.5">
        {others.map(({ serial, ready, status }) => (
          <Option
            key={serial}
            title={nameOf(serial)}
            about={ready ? "Connected" : whyNot(status)}
            disabled={!ready}
            onClick={() => onChoose({ serial })}
          />
        ))}
        {!others.length && (
          <p role="status" className="flex h-9 items-center gap-2.5 text-muted">
            <span
              aria-hidden="true"
              className="size-4 animate-spin rounded-full border-2 border-line border-t-accent motion-reduce:animate-none"
            />
            Waiting for a device
          </p>
        )}
        <ol className="grid list-decimal gap-1 pl-5 text-muted">
          <li>Turn on USB debugging in its developer options</li>
          <li>Plug it into {HOST}</li>
          <li>Allow USB debugging on the phone</li>
        </ol>
      </div>
      <Foot>
        <Button onClick={onBack}>Back</Button>
      </Foot>
    </>
  );
}

function AddressStep({ onBack, onChoose }: StepProps) {
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const address = new FormData(event.currentTarget).get("address");
    if (typeof address === "string" && address.trim()) onChoose({ address });
  };
  return (
    <form onSubmit={submit}>
      <input
        name="address"
        required
        aria-label="Address"
        placeholder="192.168.1.5:5555"
        autoComplete="off"
        spellCheck={false}
        className={`${field} w-full`}
      />
      <Foot>
        <Button onClick={onBack}>Back</Button>
        <Button type="submit" variant="primary">
          Connect
        </Button>
      </Foot>
    </form>
  );
}

function WhoStep({ serial, onClose }: { serial: string; onClose: () => void }) {
  const { setupOf, saveDevice, saveAccount } = useSettings();
  const labelOf = useAccountLabel();
  const navigate = useNavigate();
  const nameOf = useNames();
  const start = useMutation(startMutation());
  const find = useFindAccounts(serial);
  const { accounts } = setupOf(serial);
  const several = accounts.some(({ open }) => !open);
  const nobody = !accounts.some((account) => account.on);
  // Someone new wants to see what it will do.
  const only = accounts.length === 1 ? accounts[0] : undefined;
  const look = async () => {
    onClose();
    if (only) await navigate({ to: "/accounts/$id", params: { id: only.id } });
  };
  const play = async () => {
    await start.mutateAsync({ path: { serial } });
    await navigate({ to: "/devices/$serial", params: { serial } });
  };
  return (
    <>
      <div>
        <Row label="Name">
          <span className="w-56">
            <TextField value={nameOf(serial)} onChange={(name) => saveDevice(serial, { name })} />
          </span>
        </Row>
      </div>
      <div className="mt-3 border-t border-line pt-3">
        {several ? (
          <ul>
            {accounts.map((account) => (
              <li key={account.id} className="grid gap-2 border-t border-line py-3 first:border-0">
                <div className="flex items-center justify-between gap-3">
                  <AccountName id={account.id} />
                  <Switch
                    label={`Play ${labelOf(account.id)}`}
                    checked={account.on}
                    onChange={(on) => saveAccount(account, { on })}
                  />
                </div>
                <Twin account={account} />
              </li>
            ))}
          </ul>
        ) : (
          <p>Plays the current village</p>
        )}
        <div className="mt-2 flex flex-wrap items-center gap-3">
          <Button disabled={find.isPending} onClick={() => find.mutate({ path: { serial } })}>
            {find.isPending ? "Searching" : several ? "Look again" : "Find more accounts"}
          </Button>
          <Problem error={find.error ?? start.error} />
        </div>
      </div>
      <Foot>
        <Button onClick={() => void look()}>{only ? "Open settings" : "Done"}</Button>
        <Button
          variant="primary"
          disabled={nobody || find.isPending}
          onClick={() => play().catch(() => {})}
        >
          Start playing
        </Button>
      </Foot>
    </>
  );
}
