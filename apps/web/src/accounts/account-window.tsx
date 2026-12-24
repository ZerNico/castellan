// An account itself, apart from its settings: its name, how long it plays, and forgetting it.

import { useNavigate } from "@tanstack/react-router";
import { useNames } from "../device";
import { useSettings } from "../settings";
import { useAccountLabel, useAccounts } from "../ui/account";
import { DeleteButton } from "../ui/confirm";
import { Row, TextField } from "../ui/controls";
import { Problem } from "../ui/problem";
import { Window } from "../ui/window";

export function AccountWindow({ id, onClose }: { id: string; onClose: () => void }) {
  const { problem, setupOf, saveAccount, removeAccount } = useSettings();
  const navigate = useNavigate();
  const known = useAccounts().find(({ account }) => account.id === id);
  const label = useAccountLabel()(id);
  const device = useNames()(known?.serial ?? "");
  if (!known) return null;
  const { account, serial, alone } = known;
  const { minutes } = setupOf(serial);
  return (
    <Window title={label} onClose={onClose}>
      <Problem error={problem} />
      <div>
        <Row label="Name">
          <span className="w-60 min-w-0">
            <TextField
              value={account.name ?? ""}
              ifEmpty={account.open ? device : "As in the game"}
              onChange={(name) => saveAccount(account, { name: name || null })}
            />
          </span>
        </Row>
        {!alone && (
          <Row label="Minutes per turn">
            <TextField
              numeric
              value={account.minutes === null ? "" : String(account.minutes)}
              ifEmpty={String(minutes)}
              onChange={(text) => {
                const next = Number(text);
                if (!text) saveAccount(account, { minutes: null });
                else if (Number.isInteger(next)) {
                  saveAccount(account, { minutes: Math.min(1440, Math.max(5, next)) });
                }
              }}
            />
          </Row>
        )}
      </div>
      {!alone && (
        <div className="mt-3 border-t border-line pt-3">
          <DeleteButton
            name={label}
            label="Remove account"
            onDelete={() => {
              removeAccount(id);
              void navigate({ to: "/accounts" });
            }}
          />
        </div>
      )}
    </Window>
  );
}
