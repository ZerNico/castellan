// The accounts signed in on a device: who plays, in which order, and with which config. They
// have no names here, only what the game's list shows.

import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { Account, Named, Setup } from "../generated";
import { findAccountsMutation, settingsOptions } from "../generated/@tanstack/react-query.gen";
import { DeleteButton } from "../ui/confirm";
import { Choice, RemoveButton, Switch } from "../ui/controls";
import { Sortable } from "../ui/sortable";

/** Looks up who is signed in. The game is opened for that, and it takes some seconds. */
export function useFindAccounts(serial: string) {
  const queries = useQueryClient();
  return useMutation({
    ...findAccountsMutation({ path: { serial } }),
    onSuccess: () => queries.invalidateQueries({ queryKey: settingsOptions().queryKey }),
  });
}

/** With `simple`, only who plays. */
export function Accounts({
  setup,
  configs,
  simple = false,
  onChange,
}: {
  setup: Setup;
  configs: Named[];
  simple?: boolean;
  onChange: (accounts: Account[]) => void;
}) {
  const { accounts } = setup;
  const options = configs.map(({ id, name }) => ({ value: id, label: name }));
  const fallback = options.find(({ value }) => value === setup.config) ?? options[0];
  return (
    <Sortable
      label="Accounts"
      value={accounts.map(({ id }) => id)}
      name={(id) => `account ${accounts.findIndex((account) => account.id === id) + 1}`}
      onChange={(ids) =>
        onChange(ids.flatMap((id) => accounts.find((account) => account.id === id) ?? []))
      }
      render={(id) => {
        const account = accounts.find((other) => other.id === id);
        if (!account) return null;
        const set = (change: Partial<Account>) =>
          onChange(accounts.map((other) => (other.id === id ? { ...other, ...change } : other)));
        const place = accounts.indexOf(account) + 1;
        return (
          <div className="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-1 py-1.5">
            <img
              src={`/api/accounts/${id}/picture`}
              alt={`Account ${place}`}
              className={`h-14 max-w-full min-w-0 rounded-lg object-cover object-left ${account.on ? "" : "opacity-50"}`}
            />
            <div className="ml-auto flex items-center gap-2">
              {!simple && options.length > 1 && (
                <Choice
                  label={`Config of account ${place}`}
                  value={account.config ?? ""}
                  options={[{ value: "", label: `${fallback?.label} (device)` }, ...options]}
                  onChange={(config) => set({ config: config || null })}
                />
              )}
              <Switch
                label={`Play account ${place}`}
                checked={account.on}
                onChange={(on) => set({ on })}
              />
              {!simple && (
                <DeleteButton
                  name={`account ${place}`}
                  onDelete={() => onChange(accounts.filter((other) => other !== account))}
                >
                  {(ask) => <RemoveButton label={`Forget account ${place}`} onClick={ask} />}
                </DeleteButton>
              )}
            </div>
          </div>
        );
      }}
    />
  );
}
