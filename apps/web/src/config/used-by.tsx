import { useDevice, useNames } from "../device";
import type { Settings } from "../generated";
import { AccountName } from "../ui/account";

/** Which devices and accounts play with a config. A single one is used by all of them. */
export function UsedBy({ settings, id }: { settings: Settings; id: string }) {
  const { devices } = useDevice();
  const nameOf = useNames();
  const first = settings.configs[0]?.id;
  const known = new Set([
    ...devices.filter(({ ready }) => ready).map(({ serial }) => serial),
    ...Object.keys(settings.devices),
  ]);
  const users = [...known].map((serial) => {
    const setup = settings.devices[serial];
    const own = setup?.config ?? first;
    const accounts = setup?.accounts.filter((account) => account.on) ?? [];
    const here = accounts.filter((account) => (account.config ?? own) === id);
    return { serial, here, uses: here.length > 0 || (!accounts.length && own === id) };
  });
  const used = users.filter((user) => user.uses);
  if (settings.configs.length < 2) return null;
  return (
    <p className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-muted">
      {used.length ? "Used by" : "Not used"}
      {used.map(({ serial, here }) => (
        <span key={serial} className="flex items-center gap-1.5 text-fg">
          {nameOf(serial)}
          {here.map((account) => (
            <AccountName
              key={account.id}
              id={account.id}
              place={(settings.devices[serial]?.accounts.indexOf(account) ?? 0) + 1}
            />
          ))}
        </span>
      ))}
    </p>
  );
}
