import type { Config, Named } from "../generated";
import { useSettings } from "../settings";
import { AccountName, useAccounts } from "../ui/account";
import { Window } from "../ui/window";

/** Takes over the settings of another account, once. */
export function CopyWindow({
  to,
  whose,
  onClose,
  onCopy,
}: {
  to: Named;
  /** What's replaced. */
  whose: string;
  onClose: () => void;
  onCopy: (config: Config) => void;
}) {
  const { settings } = useSettings();
  const accounts = useAccounts();
  const others = settings?.configs.filter(({ id }) => id !== to.id) ?? [];
  return (
    <Window title="Copy from another account" onClose={onClose}>
      <p className="mb-3 text-muted">It replaces {whose}.</p>
      <ul className="grid gap-2">
        {others.map(({ id, name, config }) => {
          const users = accounts.filter(({ account }) => account.config === id);
          return (
            <li key={id}>
              <button
                type="button"
                onClick={() => {
                  onCopy(config);
                  onClose();
                }}
                className="flex min-h-12 w-full items-center gap-3 rounded-xl border border-line px-3.5 text-left font-semibold hover:border-accent hover:bg-tint"
              >
                {name}
                <span
                  className={`flex min-w-0 gap-3 overflow-hidden ${name ? "font-normal text-muted" : ""}`}
                >
                  {users.map(({ account }) => (
                    <AccountName key={account.id} id={account.id} />
                  ))}
                </span>
              </button>
            </li>
          );
        })}
      </ul>
    </Window>
  );
}
