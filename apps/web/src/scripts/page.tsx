// Attack scripts: which one, its code, and what it can use.

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate, useParams } from "@tanstack/react-router";
import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import type { Script, Settings, Types, Village } from "../generated";
import {
  addScriptMutation,
  checkScriptMutation,
  removeScriptMutation,
  saveScriptMutation,
  scriptTypesOptions,
  settingsOptions,
} from "../generated/@tanstack/react-query.gen";
import { message, SAVING } from "../settings";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { ConfirmDelete } from "../ui/confirm";
import { Add, Choice, TextField } from "../ui/controls";
import { Waiting } from "../ui/waiting";
import { Trial } from "./trial";

// Large, and only needed here.
const Editor = lazy(() => import("./editor").then((module) => ({ default: module.Editor })));

const VILLAGES: { village: Village; title: string }[] = [
  { village: "home", title: "Home village" },
  { village: "builder", title: "Builder Base" },
];

/** How long after typing the script is saved and checked. */
const REST = 600;

export function ScriptsPage() {
  const { id } = useParams({ strict: false });
  const { data: settings } = useQuery(settingsOptions());
  const queries = useQueryClient();
  const navigate = useNavigate();
  const add = useMutation(addScriptMutation());
  if (!settings) return <Waiting />;
  const { scripts } = settings;
  const script = scripts.find((one) => one.id === id) ?? scripts[0];
  const create = async (village: Village) => {
    const made = await add.mutateAsync({ body: { name: "New script", village } });
    await queries.invalidateQueries({ queryKey: settingsOptions().queryKey });
    await navigate({ to: "/scripts/$id", params: { id: made.id } });
  };
  return (
    <div className="grid items-start gap-5 md:grid-cols-[13rem_minmax(0,1fr)]">
      <div className="flex items-center gap-3 md:hidden">
        {script && (
          <Choice
            label="Script"
            value={script.id}
            options={VILLAGES.flatMap(({ village, title }) =>
              scripts
                .filter((one) => one.village === village)
                .map((one) => ({
                  value: one.id,
                  label: village === "home" ? one.name : `${one.name}, ${title}`,
                })),
            )}
            onChange={(next) => void navigate({ to: "/scripts/$id", params: { id: next } })}
          />
        )}
        <Add
          label="New script"
          options={VILLAGES.map(({ village, title }) => ({ value: village, label: title }))}
          onAdd={(village) => void create(village === "home" ? "home" : "builder")}
        />
      </div>
      <nav aria-label="Scripts" className="grid gap-5 max-md:hidden">
        {VILLAGES.map(({ village, title }) => (
          <section key={village} className="grid gap-1.5">
            <h2 className="px-2.5 text-muted">{title}</h2>
            <ul className="grid gap-0.5">
              {scripts
                .filter((one) => one.village === village)
                .map((one) => (
                  <li key={one.id}>
                    <Link
                      to="/scripts/$id"
                      params={{ id: one.id }}
                      aria-current={one === script ? "page" : undefined}
                      className="flex min-h-10 items-center rounded-lg px-2.5 hover:bg-card aria-[current=page]:bg-card aria-[current=page]:font-semibold"
                    >
                      <span className="truncate">{one.name}</span>
                    </Link>
                  </li>
                ))}
            </ul>
            <div>
              <Button onClick={() => create(village)}>New script</Button>
            </div>
          </section>
        ))}
      </nav>
      {script ? (
        <Open key={script.id} script={script} />
      ) : (
        <p className="text-muted">A script plays an attack instead of the bot</p>
      )}
    </div>
  );
}

function Open({ script }: { script: Script }) {
  const { id, name } = script;
  const queries = useQueryClient();
  const navigate = useNavigate();
  const onSuccess = (settings: Settings) =>
    queries.setQueryData(settingsOptions().queryKey, settings);
  const save = useMutation({ ...saveScriptMutation(), mutationKey: SAVING, onSuccess });
  const remove = useMutation({ ...removeScriptMutation(), mutationKey: SAVING, onSuccess });
  const check = useMutation(checkScriptMutation());
  const { data: types } = useQuery(scriptTypesOptions({ path: { village: script.village } }));
  const [asking, setAsking] = useState(false);
  const [wrong, setWrong] = useState<string | null>(null);
  // Only what was typed here and isn't saved yet. Otherwise it's the server's.
  const [typed, setTyped] = useState<string | null>(null);
  const text = typed ?? script.text;

  const { mutate: look } = check;
  const { mutateAsync } = save;
  const store = useCallback(
    async (next: string) => {
      await mutateAsync({ path: { id }, body: { name, text: next } }).catch(() => {});
      setTyped((now) => (now === next ? null : now));
    },
    [mutateAsync, id, name],
  );
  useEffect(() => {
    const timer = setTimeout(() => look({ body: { text } }), REST);
    return () => clearTimeout(timer);
  }, [text, look]);
  useEffect(() => {
    if (typed === null) return;
    const timer = setTimeout(() => void store(typed), REST);
    return () => clearTimeout(timer);
  }, [typed, store]);
  // Also what was typed right before leaving.
  const last = useRef({ typed, store });
  useEffect(() => {
    last.current = { typed, store };
  }, [typed, store]);
  useEffect(
    () => () => {
      const { typed: rest, store: now } = last.current;
      if (rest !== null) void now(rest);
    },
    [],
  );

  const problem = save.error ?? remove.error;
  const mistake = wrong ?? check.data?.mistake;
  return (
    <div className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <div className="min-w-40 flex-1 sm:max-w-64">
          <TextField
            label="Name"
            value={name}
            onChange={(next) => save.mutate({ path: { id }, body: { name: next, text } })}
          />
        </div>
        <Button onClick={() => setAsking(true)}>Delete</Button>
        <ConfirmDelete
          name={name}
          open={asking}
          onClose={() => setAsking(false)}
          onDelete={() => {
            // If it's still used, it stays and says so.
            remove
              .mutateAsync({ path: { id } })
              .then(() => navigate({ to: "/scripts" }))
              .catch(() => {});
          }}
        />
        <span role="status" className={mistake ? "text-danger" : "text-muted"}>
          {mistake ?? (typed === null ? "Saved" : "")}
        </span>
      </div>
      {problem && (
        <p role="alert" className="text-danger">
          {message(problem)}
        </p>
      )}
      <Suspense fallback={<Waiting />}>
        {types && (
          <Editor
            label="Script"
            text={text}
            onChange={setTyped}
            types={named(types)}
            onProblem={setWrong}
          />
        )}
        {types && script.village === "home" && (
          <Trial
            text={text}
            names={[...(types.names["UnitName"] ?? []), ...(types.names["SpellName"] ?? [])]}
          />
        )}
        {types && (
          <Card title="What a script can use">
            <div className="max-h-96 overflow-y-auto">
              <Editor label="What a script can use" text={types.text} />
            </div>
          </Card>
        )}
      </Suspense>
    </div>
  );
}

/** The types with the names from the game, so the editor can suggest them. */
function named({ text, names }: Types) {
  return Object.entries(names).reduce((types, [type, all]) => {
    // Others are allowed, too: the game gets new ones before the bot knows them.
    const known = all.map((name) => JSON.stringify(name)).join(" | ");
    return types.replace(`type ${type} = string;`, `type ${type} = ${known} | (string & {});`);
  }, text);
}
