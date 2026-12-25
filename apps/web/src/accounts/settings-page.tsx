// An account's settings: a menu with the sections, and the open one.

import { useQuery } from "@tanstack/react-query";
import { Link, useParams } from "@tanstack/react-router";
import { ChevronLeftIcon, ChevronRightIcon, UsersIcon } from "lucide-react";
import { useEffect } from "react";
import { SECTIONS } from "../config/sections";
import { chooseDevice } from "../device";
import type { Config } from "../generated";
import { choicesOptions } from "../generated/@tanstack/react-query.gen";
import { useSettings } from "../settings";
import { AccountName, useAccounts } from "../ui/account";
import { ConfigId } from "../ui/remember";
import { buttonClass } from "../ui/button";
import { Waiting } from "../ui/waiting";
import { Header } from "./header";

export function AccountPage() {
  const { id, section: open } = useParams({ strict: false });
  const { settings, error, problem, saving, saveConfig } = useSettings();
  const { data: choices, error: missing } = useQuery(choicesOptions());
  const accounts = useAccounts();
  const known = accounts.find(({ account }) => account.id === id);
  const serial = known?.serial;
  // The header is about the same device then.
  useEffect(() => {
    if (serial) chooseDevice(serial);
  }, [serial]);
  if (!settings || !choices) return <Waiting error={error ?? missing} />;
  const named = settings.configs.find((config) => config.id === known?.account.config);
  if (!known || !named) {
    return (
      <div className="grid justify-items-center gap-3 py-16 text-center">
        <p className="text-muted">Account not found</p>
        <Link to="/accounts" className={buttonClass("primary")}>
          All accounts
        </Link>
      </div>
    );
  }

  const { account } = known;
  const users = accounts.filter((one) => one.account.config === named.id).length;
  const section = SECTIONS.find((one) => one.id === open) ?? SECTIONS[0]!;
  // A phone shows either the menu or a section, a wide screen both.
  const chosen = SECTIONS.some((one) => one.id === open);
  return (
    <div className="grid grid-cols-[minmax(0,1fr)] gap-4">
      <div className={chosen ? "max-md:hidden" : ""}>
        <Header known={known} named={named} settings={settings} section={open} />
      </div>
      <div className="grid grid-cols-[minmax(0,1fr)] items-start gap-5 md:grid-cols-[13rem_minmax(0,42rem)]">
        <Menu id={account.id} config={named.config} section={section.id} chosen={chosen} />
        <div
          className={`grid min-w-0 grid-cols-[minmax(0,1fr)] gap-3 ${chosen ? "" : "max-md:hidden"}`}
        >
          <div className="flex min-h-9 items-center gap-1">
            <Link
              to="/accounts/$id"
              params={{ id: account.id }}
              aria-label="Back"
              className="-ml-2 grid size-9 place-items-center rounded-lg md:hidden"
            >
              <ChevronLeftIcon aria-hidden="true" className="size-5" />
            </Link>
            <h2 className="shrink-0 text-lg font-semibold">{section.name}</h2>
            <span className="ml-auto flex min-w-0 items-center gap-3 text-muted">
              <span className="flex min-w-0 md:hidden">
                {named.name === null ? (
                  <AccountName id={account.id} />
                ) : (
                  <span className="flex min-w-0 items-center gap-1.5">
                    <UsersIcon aria-label="Shared" className="size-4 shrink-0" />
                    <span className="truncate">{named.name}</span>
                    <span className="shrink-0">({users})</span>
                  </span>
                )}
              </span>
              <span role="status" className="w-18 shrink-0 text-right">
                {saving ? "Saving" : problem ? "Not saved" : "Saved"}
              </span>
            </span>
          </div>
          <ConfigId.Provider value={named.id}>
            <section.Page
              key={`${named.id}-${section.id}`}
              config={named.config}
              choices={choices}
              save={(change) => saveConfig(named.id, change)}
            />
          </ConfigId.Provider>
        </div>
      </div>
    </div>
  );
}

function Menu({
  id: account,
  config,
  section,
  chosen,
}: {
  id: string;
  config: Config;
  section: string;
  chosen: boolean;
}) {
  return (
    <nav
      aria-label="Settings"
      // It stays in view if all of it fits.
      className={`self-start md:[@media(min-height:35rem)]:sticky md:top-18 ${chosen ? "max-md:hidden" : ""}`}
    >
      <ul className="max-md:overflow-hidden max-md:rounded-xl max-md:border max-md:border-line max-md:bg-card md:grid md:grid-cols-[minmax(0,1fr)] md:gap-0.5">
        {SECTIONS.map(({ id, name, Icon, state }) => (
          <li key={id} className="max-md:border-t max-md:border-line max-md:first:border-0">
            <Link
              to="/accounts/$id/$section"
              params={{ id: account, section: id }}
              aria-current={id === section ? "page" : undefined}
              className="flex items-center gap-3 rounded-lg px-2.5 py-2 hover:bg-card max-md:min-h-14 md:aria-[current=page]:bg-card"
            >
              <Icon className="size-4.5 shrink-0 text-muted" />
              <span className="min-w-0 flex-1">
                <span className="block font-semibold">{name}</span>
                <span className="block truncate text-muted">{state(config) ?? "Off"}</span>
              </span>
              <ChevronRightIcon aria-hidden="true" className="size-4 text-muted md:hidden" />
            </Link>
          </li>
        ))}
      </ul>
    </nav>
  );
}
