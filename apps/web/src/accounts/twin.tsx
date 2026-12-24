import { useNames } from "../device";
import type { Account } from "../generated";
import { useSettings } from "../settings";
import { useAccounts } from "../ui/account";
import { Button } from "../ui/button";

/** For an account that's on another device, too: it can move here. */
export function Twin({ account }: { account: Account }) {
  const { moveAccount } = useSettings();
  const nameOf = useNames();
  const twin = useAccounts().find((known) => known.account.id === account.twin);
  if (!twin) return null;
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
      <span className="min-w-0 flex-1 text-muted">
        Also on {nameOf(twin.serial)}, only one of them can play
      </span>
      <Button onClick={() => moveAccount(account.id, twin.account.id).catch(() => {})}>
        Move here
      </Button>
    </div>
  );
}
