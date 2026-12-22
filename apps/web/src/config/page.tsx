// The configs: which one, a menu with its sections, and the open one.

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate, useParams } from "@tanstack/react-router";
import {
  AlertDialog,
  AlertDialogClose,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@ui-sdk/react/alert-dialog";
import { ChevronLeftIcon, ChevronRightIcon } from "lucide-react";
import type { Named } from "../generated";
import {
  addConfigMutation,
  choicesOptions,
  settingsOptions,
} from "../generated/@tanstack/react-query.gen";
import { useSettings } from "../settings";
import { Button, buttonClass } from "../ui/button";
import { Choice, TextField } from "../ui/controls";
import { GROUPS, SECTIONS } from "./sections";

export function ConfigPage() {
  const { id, section: open } = useParams({ strict: false });
  const { settings, problem, saveConfig, removeConfig } = useSettings();
  const { data: choices } = useQuery(choicesOptions());
  const named = settings?.configs.find((c) => c.id === id) ?? settings?.configs[0];
  if (!settings || !named || !choices) return null;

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
      </div>
      {problem && (
        <p role="alert" className="text-danger">
          {problem}
        </p>
      )}
      <div className="grid items-start gap-5 md:grid-cols-[13rem_minmax(0,42rem)]">
        <Menu named={named} section={section.id} chosen={chosen} />
        <div className={`grid gap-3 ${chosen ? "" : "max-md:hidden"}`}>
          <div className="flex min-h-9 items-center gap-1">
            <Link
              to="/config/$id"
              params={{ id: named.id }}
              aria-label="Back"
              className="-ml-2 grid size-9 place-items-center rounded-lg md:hidden"
            >
              <ChevronLeftIcon aria-hidden="true" className="size-5" />
            </Link>
            <h1 className="text-lg font-semibold">{section.name}</h1>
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
    <nav aria-label="Config" className={`grid gap-4 ${chosen ? "max-md:hidden" : ""}`}>
      {GROUPS.map((group) => (
        <div key={group.name}>
          <h2 className="mb-1 px-2.5 text-muted">{group.name}</h2>
          <ul className="max-md:overflow-hidden max-md:rounded-xl max-md:border max-md:border-line max-md:bg-card">
            {group.sections.map(({ id, name, Icon, on }) => {
              const state = on(named.config);
              return (
                <li key={id} className="max-md:border-t max-md:border-line max-md:first:border-0">
                  <Link
                    to="/config/$id/$section"
                    params={{ id: named.id, section: id }}
                    aria-current={id === section ? "page" : undefined}
                    className="flex h-10 items-center gap-2.5 rounded-lg px-2.5 hover:bg-card max-md:h-12 md:aria-[current=page]:bg-card md:aria-[current=page]:font-semibold"
                  >
                    <Icon className="size-4 shrink-0 text-muted" />
                    <span className="flex-1">{name}</span>
                    {state !== null && (
                      <span className={state ? "text-accent-deep" : "text-muted"}>
                        {state ? "On" : "Off"}
                      </span>
                    )}
                    <ChevronRightIcon aria-hidden="true" className="size-4 text-muted md:hidden" />
                  </Link>
                </li>
              );
            })}
          </ul>
        </div>
      ))}
    </nav>
  );
}

function Header({
  named,
  section,
  configs,
  onRename,
  onRemove,
}: {
  named: Named;
  section: string;
  configs: Named[];
  onRename: (name: string) => void;
  onRemove: () => Promise<unknown>;
}) {
  const navigate = useNavigate();
  const queries = useQueryClient();
  const add = useMutation(addConfigMutation());
  const open = (id: string) => navigate({ to: "/config/$id/$section", params: { id, section } });
  const copy = async () => {
    const body = { name: `${named.name} copy`, copy: named.id };
    const { id } = await add.mutateAsync({ body });
    await queries.invalidateQueries({ queryKey: settingsOptions().queryKey });
    await open(id);
  };
  return (
    <div className="flex flex-wrap items-center gap-2">
      {configs.length > 1 && (
        <Choice
          label="Config"
          value={named.id}
          options={configs.map(({ id, name }) => ({ value: id, label: name }))}
          onChange={(id) => void open(id)}
        />
      )}
      <div className="min-w-40 flex-1 sm:max-w-64">
        <TextField label="Name" value={named.name} onChange={onRename} />
      </div>
      <Button onClick={copy}>Copy</Button>
      {configs.length > 1 && (
        <AlertDialog>
          <AlertDialogTrigger className={buttonClass("plain")}>Delete</AlertDialogTrigger>
          <AlertDialogContent className="m-auto w-80 max-w-[calc(100%-2rem)] rounded-xl bg-card p-4 text-fg shadow-xl backdrop:bg-black/40">
            <AlertDialogTitle className="font-semibold">Delete {named.name}?</AlertDialogTitle>
            <AlertDialogDescription className="mt-1 text-muted">
              This can&apos;t be undone.
            </AlertDialogDescription>
            <div className="mt-4 flex justify-end gap-2">
              <AlertDialogClose className={buttonClass("plain")}>Cancel</AlertDialogClose>
              <AlertDialogClose
                className={buttonClass("danger")}
                onClick={() => void onRemove().catch(() => {})}
              >
                Delete
              </AlertDialogClose>
            </div>
          </AlertDialogContent>
        </AlertDialog>
      )}
    </div>
  );
}
