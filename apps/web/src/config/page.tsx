// The configs: which one, a menu with its sections, and the open one.

import { useQuery } from "@tanstack/react-query";
import { Link, useParams } from "@tanstack/react-router";
import { ChevronLeftIcon, ChevronRightIcon } from "lucide-react";
import type { Named } from "../generated";
import { choicesOptions } from "../generated/@tanstack/react-query.gen";
import { useSettings } from "../settings";
import { Problem } from "../ui/problem";
import { Waiting } from "../ui/waiting";
import { Header } from "./header";
import { SECTIONS } from "./sections";
import { UsedBy } from "./used-by";

export function ConfigPage() {
  const { id, section: open } = useParams({ strict: false });
  const { settings, error, problem, saving, saveConfig, removeConfig } = useSettings();
  const { data: choices, error: missing } = useQuery(choicesOptions());
  const named = settings?.configs.find((c) => c.id === id) ?? settings?.configs[0];
  if (!settings || !named || !choices) return <Waiting error={error ?? missing} />;

  const section = SECTIONS.find((s) => s.id === open) ?? SECTIONS[0]!;
  // A phone shows either the menu or a section, a wide screen both.
  const chosen = SECTIONS.some((s) => s.id === open);
  return (
    <div className="grid gap-4">
      <div className={chosen ? "max-md:hidden" : ""}>
        <Header
          named={named}
          section={section.id}
          configs={settings.configs}
          onRename={(name) => saveConfig(named.id, { name, config: named.config })}
          onRemove={() => removeConfig(named.id)}
        />
        <UsedBy settings={settings} id={named.id} />
      </div>
      <Problem error={problem} />
      <div className="grid grid-cols-[minmax(0,1fr)] items-start gap-5 md:grid-cols-[13rem_minmax(0,42rem)]">
        <Menu named={named} section={section.id} chosen={chosen} />
        <div
          className={`grid min-w-0 grid-cols-[minmax(0,1fr)] gap-3 ${chosen ? "" : "max-md:hidden"}`}
        >
          <div className="flex min-h-9 items-center gap-1">
            <Link
              to="/config/$id"
              params={{ id: named.id }}
              aria-label="Back"
              className="-ml-2 grid size-9 place-items-center rounded-lg md:hidden"
            >
              <ChevronLeftIcon aria-hidden="true" className="size-5" />
            </Link>
            <h2 className="text-lg font-semibold">{section.name}</h2>
            <span className="ml-auto truncate text-muted">
              <span className="md:hidden">{named.name}, </span>
              <span role="status">{saving ? "Saving" : problem ? "Not saved" : "Saved"}</span>
            </span>
          </div>
          <section.Page
            key={`${named.id}-${section.id}`}
            config={named.config}
            choices={choices}
            save={(change) =>
              saveConfig(named.id, { name: named.name, config: { ...named.config, ...change } })
            }
          />
        </div>
      </div>
    </div>
  );
}

function Menu({ named, section, chosen }: { named: Named; section: string; chosen: boolean }) {
  return (
    <nav aria-label="Config" className={chosen ? "max-md:hidden" : ""}>
      <ul className="max-md:overflow-hidden max-md:rounded-xl max-md:border max-md:border-line max-md:bg-card md:grid md:grid-cols-[minmax(0,1fr)] md:gap-0.5">
        {SECTIONS.map(({ id, name, Icon, state }) => (
          <li key={id} className="max-md:border-t max-md:border-line max-md:first:border-0">
            <Link
              to="/config/$id/$section"
              params={{ id: named.id, section: id }}
              aria-current={id === section ? "page" : undefined}
              className="flex items-center gap-3 rounded-lg px-2.5 py-2 hover:bg-card max-md:min-h-14 md:aria-[current=page]:bg-card"
            >
              <Icon className="size-4.5 shrink-0 text-muted" />
              <span className="min-w-0 flex-1">
                <span className="block font-semibold">{name}</span>
                <span className="block truncate text-muted">{state(named.config) ?? "Off"}</span>
              </span>
              <ChevronRightIcon aria-hidden="true" className="size-4 text-muted md:hidden" />
            </Link>
          </li>
        ))}
      </ul>
    </nav>
  );
}
