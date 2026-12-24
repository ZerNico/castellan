import { useNavigate } from "@tanstack/react-router";
import { useNames } from "../device";
import { useSettings } from "../settings";
import { AccountName, useAccounts } from "../ui/account";
import { Problem } from "../ui/problem";
import { Window } from "../ui/window";

/** Says which account of another device this one is. */
export function MoveWindow({
  id,
  serial,
  onClose,
}: {
  id: string;
  serial: string;
  onClose: () => void;
}) {
  const { problem, moveAccount } = useSettings();
  const nameOf = useNames();
  const navigate = useNavigate();
  const others = useAccounts().filter((known) => known.serial !== serial);
  const move = async (from: string) => {
    await moveAccount(id, from);
    // It has the other one's id from now on.
    await navigate({ to: "/accounts/$id", params: { id: from } });
    onClose();
  };
  return (
    <Window title="Which account is this?" onClose={onClose}>
      <p className="mb-3 text-muted">
        Its name, settings and attacks come here, and it&apos;s gone from the other device.
      </p>
      <Problem error={problem} />
      <ul className="grid gap-2">
        {others.map(({ account, serial: there }) => (
          <li key={account.id}>
            <button
              type="button"
              onClick={() => void move(account.id).catch(() => {})}
              className="flex min-h-12 w-full items-center justify-between gap-3 rounded-xl border border-line px-3.5 text-left hover:border-accent hover:bg-tint"
            >
              <span className="flex min-w-0 font-semibold">
                <AccountName id={account.id} />
              </span>
              <span className="truncate text-muted">{nameOf(there)}</span>
            </button>
          </li>
        ))}
      </ul>
    </Window>
  );
}
