// Whose settings are open, whether they're its own, and what can be done with all of them.

import { Link, useNavigate } from "@tanstack/react-router";
import { Dialog, DialogContent, DialogTitle } from "@ui-sdk/react/dialog";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/react/menu";
import { Select, SelectContent, SelectItem, SelectTrigger } from "@ui-sdk/react/select";
import { ChevronDownIcon, ChevronLeftIcon, EllipsisIcon } from "lucide-react";
import { useState } from "react";
import { exportConfig, importConfig } from "../config/share";
import type { Config, Named, Settings } from "../generated";
import { useSettings } from "../settings";
import { AccountName, type Known, useAccountLabel, useAccounts } from "../ui/account";
import { Button } from "../ui/button";
import { Confirm, windowClass } from "../ui/confirm";
import { Choice, field, option, popup } from "../ui/controls";
import { Problem } from "../ui/problem";
import { AccountWindow } from "./account-window";
import { CopyWindow } from "./copy-window";
import { MoveWindow } from "./move-window";
import { Twin } from "./twin";

const OWN = "own";
const SHARE = "share";

type Asking =
  | { what: "share" | "rename" | "defaults" | "delete" | "copy" | "account" | "move" }
  | { what: "use"; id: string }
  | { what: "import"; config: Config };

export function Header({
  known: { account, serial, alone },
  named,
  settings: { configs },
  section,
}: {
  known: Known;
  named: Named;
  settings: Settings;
  section: string | undefined;
}) {
  const { chooseConfig, renameConfig, replaceConfig, removeConfig } = useSettings();
  const accounts = useAccounts();
  const labelOf = useAccountLabel();
  const [asking, setAsking] = useState<Asking | null>(null);
  const [problem, setProblem] = useState<unknown>(null);
  const close = () => setAsking(null);
  const usersOf = (id: string) => accounts.filter((one) => one.account.config === id);
  const others = usersOf(named.id).filter((one) => one.account.id !== account.id);
  const shared = configs.filter(({ name }) => name !== null);
  const nameOf = (id: string) => configs.find((one) => one.id === id)?.name ?? "";
  /** Whom a change of everything is about. */
  const whose = named.name
    ? `${named.name}${others.length ? `, for ${others.length + 1} accounts` : ""}`
    : "this account's settings";
  const act = async (what: string) => {
    setProblem(null);
    try {
      if (what === "export") {
        exportConfig(named.name ?? labelOf(account.id), named.config);
      } else if (what === "import") {
        const config = await importConfig();
        if (config) setAsking({ what, config });
      } else {
        setAsking({ what } as Asking);
      }
    } catch (error) {
      setProblem(error);
    }
  };
  return (
    <div className="grid gap-2">
      <div className="flex flex-wrap items-center gap-2">
        <Link
          to="/accounts"
          aria-label="All accounts"
          className="-ml-2 grid size-9 place-items-center rounded-lg text-muted hover:text-fg"
        >
          <ChevronLeftIcon aria-hidden="true" className="size-5" />
        </Link>
        <AccountPicker id={account.id} accounts={accounts} section={section} />
        <span className="flex-1 max-sm:basis-full" />
        {(accounts.length > 1 || shared.length > 0) && (
          <Choice
            label="Whose settings"
            value={named.name === null ? OWN : named.id}
            options={[
              { value: OWN, label: "Own settings" },
              ...shared.map(({ id, name }) => ({
                value: id,
                label: `${name} (${usersOf(id).length})`,
              })),
              ...(named.name === null ? [{ value: SHARE, label: "Share these" }] : []),
            ]}
            onChange={(next) => {
              if (next === SHARE) setAsking({ what: "share" });
              else if (next === OWN) chooseConfig(account.id, { kind: "own" });
              // What was its own would be gone.
              else if (named.name === null) setAsking({ what: "use", id: next });
              else chooseConfig(account.id, { kind: "shared", id: next });
            }}
          />
        )}
        <Menu onAction={(what) => void act(what)}>
          <MenuTrigger
            aria-label="More"
            className="grid size-9 place-items-center rounded-lg border border-line bg-card hover:bg-page"
          >
            <EllipsisIcon aria-hidden="true" className="size-4" />
          </MenuTrigger>
          <MenuContent className={`${popup} min-w-48`}>
            {[
              ["account", alone ? "Name" : "Name and time"],
              ...(configs.length > 1 ? [["copy", "Copy from another account"]] : []),
              ...(accounts.some((one) => one.serial !== serial)
                ? [["move", "Move here from another device"]]
                : []),
              ["export", "Export to a file"],
              ["import", "Import from a file"],
              ["defaults", "Back to defaults"],
              ...(named.name !== null ? [["rename", `Rename ${named.name}`]] : []),
              ...(named.name !== null && !others.length
                ? [["delete", `Delete ${named.name}`]]
                : []),
            ].map(([value, label]) => (
              <MenuItem
                key={value}
                value={value}
                className={`${option} ${value === "delete" ? "text-danger" : ""}`}
              >
                {label}
              </MenuItem>
            ))}
          </MenuContent>
        </Menu>
      </div>
      {others.length > 0 && (
        <p className="flex flex-wrap items-center gap-x-3 gap-y-1 text-muted">
          Changes also count for
          {others.slice(0, 3).map((one) => (
            <span key={one.account.id} className="flex min-w-0 text-fg">
              <AccountName id={one.account.id} />
            </span>
          ))}
          {others.length > 3 && `and ${others.length - 3} more`}
        </p>
      )}
      {account.twin && (
        <div className="max-w-xl">
          <Twin account={account} />
        </div>
      )}
      <Problem error={problem} />
      {asking?.what === "account" && <AccountWindow id={account.id} onClose={close} />}
      {asking?.what === "move" && <MoveWindow id={account.id} serial={serial} onClose={close} />}
      {asking?.what === "copy" && (
        <CopyWindow
          to={named}
          whose={whose}
          onClose={close}
          onCopy={(config) => replaceConfig(named.id, config)}
        />
      )}
      {(asking?.what === "share" || asking?.what === "rename") && (
        <NameWindow
          title={asking.what === "share" ? "What to call them" : "New name"}
          value={named.name ?? ""}
          onClose={close}
          onSave={(name) =>
            asking.what === "share"
              ? chooseConfig(account.id, { kind: "share", name })
              : renameConfig(named.id, name)
          }
        />
      )}
      {asking?.what === "use" && (
        <Confirm
          open
          title={`Use ${nameOf(asking.id)}?`}
          about="The account's own settings are deleted."
          action="Use"
          onClose={close}
          onConfirm={() => chooseConfig(account.id, { kind: "shared", id: asking.id })}
        />
      )}
      {(asking?.what === "defaults" || asking?.what === "import") && (
        <Confirm
          open
          title={asking.what === "import" ? "Use this file?" : "Back to defaults?"}
          about={`It replaces ${whose}.`}
          action="Replace"
          onClose={close}
          onConfirm={() => replaceConfig(named.id, asking.what === "import" ? asking.config : null)}
        />
      )}
      {asking?.what === "delete" && (
        <Confirm
          open
          title={`Delete ${named.name}?`}
          about="The account keeps a copy as its own settings."
          action="Delete"
          onClose={close}
          onConfirm={() => {
            chooseConfig(account.id, { kind: "own" });
            removeConfig(named.id);
          }}
        />
      )}
    </div>
  );
}

function AccountPicker({
  id,
  accounts,
  section,
}: {
  id: string;
  accounts: Known[];
  section: string | undefined;
}) {
  const navigate = useNavigate();
  const labelOf = useAccountLabel();
  if (accounts.length < 2) {
    return (
      <span className="min-w-0 text-lg font-semibold">
        <AccountName id={id} />
      </span>
    );
  }
  return (
    <Select
      value={id}
      items={accounts.map(({ account }) => ({ value: account.id, label: labelOf(account.id) }))}
      onValueChange={(next) => {
        if (next === null || next === id) return;
        void (section
          ? navigate({ to: "/accounts/$id/$section", params: { id: next, section } })
          : navigate({ to: "/accounts/$id", params: { id: next } }));
      }}
    >
      <SelectTrigger
        aria-label="Account"
        className="flex h-9 min-w-0 items-center gap-1.5 rounded-lg text-lg font-semibold"
      >
        <AccountName id={id} />
        <ChevronDownIcon aria-hidden="true" className="size-4 shrink-0 text-muted" />
      </SelectTrigger>
      <SelectContent className={popup}>
        {accounts.map(({ account }) => (
          <SelectItem
            key={account.id}
            value={account.id}
            label={labelOf(account.id)}
            className={`${option} flex`}
          >
            <AccountName id={account.id} />
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function NameWindow({
  title,
  value,
  onClose,
  onSave,
}: {
  title: string;
  value: string;
  onClose: () => void;
  onSave: (name: string) => void;
}) {
  return (
    <Dialog open onOpenChange={(next) => !next && onClose()}>
      <DialogContent className={windowClass}>
        <DialogTitle className="font-semibold">{title}</DialogTitle>
        <form
          onSubmit={(event) => {
            event.preventDefault();
            const name = new FormData(event.currentTarget).get("name");
            if (typeof name === "string" && name.trim()) onSave(name.trim());
            onClose();
          }}
        >
          <input
            name="name"
            aria-label="Name"
            placeholder="Farm"
            autoComplete="off"
            defaultValue={value}
            className={`${field} mt-3 w-full`}
          />
          <div className="mt-4 flex justify-end gap-2">
            <Button onClick={onClose}>Cancel</Button>
            <Button type="submit" variant="primary">
              Save
            </Button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  );
}
