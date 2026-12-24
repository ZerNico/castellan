// How an account is shown: the name the user gave it, or the part of its picture with the name,
// which can't be read as text.

import { useQuery } from "@tanstack/react-query";
import { useNames } from "../device";
import type { Account } from "../generated";
import { settingsOptions } from "../generated/@tanstack/react-query.gen";

export type Known = {
  account: Account;
  serial: string;
  /** Among those on its device, from 1. */
  place: number;
  /** Whether it's the only one there. */
  alone: boolean;
};

/** The ids of villages that are just open on a device start with it, and then have its serial. */
const OPEN = "open ";

/** All accounts, with their devices. */
export function useAccounts(): Known[] {
  const { data: settings } = useQuery(settingsOptions());
  return Object.entries(settings?.devices ?? {}).flatMap(([serial, { accounts }]) =>
    accounts.map((account, i) => ({
      account,
      serial,
      place: i + 1,
      alone: accounts.length === 1,
    })),
  );
}

/** What accounts are called where a picture can't be. */
export function useAccountLabel(): (id: string) => string {
  const accounts = useAccounts();
  const nameOf = useNames();
  return (id) => {
    const known = accounts.find(({ account }) => account.id === id);
    // It's not there any more, but what it did is.
    if (!known) return id.startsWith(OPEN) ? nameOf(id.slice(OPEN.length)) : "Removed account";
    const { account, serial, place, alone } = known;
    return account.name ?? (alone ? nameOf(serial) : `${nameOf(serial)}, account ${place}`);
  };
}

/** The part of an account's picture with its name. */
export function AccountPicture({ id, onHead = false }: { id: string; onHead?: boolean }) {
  const label = useAccountLabel()(id);
  return (
    // Black on white, of which only the letters are left.
    <span
      className={`block h-6 w-44 min-w-12 overflow-hidden ${onHead ? "mix-blend-screen invert" : "mix-blend-multiply dark:mix-blend-screen dark:invert"}`}
    >
      <img
        src={`/api/accounts/${encodeURIComponent(id)}/picture`}
        alt={label}
        className="-mt-3.5 -ml-24 h-26 w-auto max-w-none"
      />
    </span>
  );
}

/** `onHead` is on the header, which is always dark. */
export function AccountName({ id, onHead }: { id: string; onHead?: boolean }) {
  const account = useAccounts().find((known) => known.account.id === id)?.account;
  const label = useAccountLabel()(id);
  const pictured = account ? !account.name && !account.open : !id.startsWith(OPEN);
  if (pictured) return <AccountPicture id={id} onHead={onHead ?? false} />;
  return <span className="min-w-0 truncate">{label}</span>;
}
