// Attack scripts: which one, its code, and what it can use.

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate, useParams } from "@tanstack/react-router";
import { lazy, Suspense, useEffect, useState } from "react";
import type { Script } from "../generated";
import {
  addScriptMutation,
  checkScriptMutation,
  removeScriptMutation,
  saveScriptMutation,
  scriptTypesOptions,
  settingsOptions,
} from "../generated/@tanstack/react-query.gen";
import { message } from "../settings";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { TextField } from "../ui/controls";

// Large, and only needed here.
const Editor = lazy(() => import("./editor").then((module) => ({ default: module.Editor })));

/** How long after typing the script is saved and checked. */
const REST = 600;

export function ScriptsPage() {
  const { id } = useParams({ strict: false });
  const { data: settings } = useQuery(settingsOptions());
  const queries = useQueryClient();
  const navigate = useNavigate();
  const add = useMutation(addScriptMutation());
  if (!settings) return null;
  const { scripts } = settings;
  const script = scripts.find((one) => one.id === id) ?? scripts[0];
  const create = async () => {
    const made = await add.mutateAsync({ body: { name: "New script", text: null } });
    await queries.invalidateQueries({ queryKey: settingsOptions().queryKey });
    await navigate({ to: "/scripts/$id", params: { id: made.id } });
  };
  return (
    <div className="grid items-start gap-5 md:grid-cols-[13rem_minmax(0,1fr)]">
      <nav aria-label="Scripts" className="grid gap-2">
        {scripts.length > 0 && (
          <ul className="grid gap-0.5">
            {scripts.map((one) => (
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
        )}
        <div>
          <Button onClick={create}>New script</Button>
        </div>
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
  const onSuccess = (settings: Parameters<typeof queries.setQueryData>[1]) =>
    queries.setQueryData(settingsOptions().queryKey, settings as never);
  const save = useMutation({ ...saveScriptMutation(), onSuccess });
  const remove = useMutation({ ...removeScriptMutation(), onSuccess });
  const check = useMutation(checkScriptMutation());
  const { data: types } = useQuery(scriptTypesOptions());
  const [text, setText] = useState(script.text);
  const { mutate: store } = save;
  const { mutate: look } = check;

  useEffect(() => {
    look({ body: { text: script.text } });
    // Only once, afterwards it's checked with every change.
    // oxlint-disable-next-line react/exhaustive-deps
  }, [look]);
  useEffect(() => {
    if (text === script.text) return;
    const timer = setTimeout(() => {
      store({ path: { id }, body: { name, text } });
      look({ body: { text } });
    }, REST);
    return () => clearTimeout(timer);
  }, [text, script.text, id, name, store, look]);

  const problem = save.error ?? remove.error;
  const mistake = check.data?.mistake;
  return (
    <div className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <div className="min-w-40 flex-1 sm:max-w-64">
          <TextField
            label="Name"
            value={name}
            onChange={(next) => store({ path: { id }, body: { name: next, text } })}
          />
        </div>
        <Button
          onClick={async () => {
            await remove.mutateAsync({ path: { id } }).catch(() => {});
            await navigate({ to: "/scripts" });
          }}
        >
          Delete
        </Button>
        <span role="status" className={mistake ? "text-danger" : "text-muted"}>
          {mistake ?? (text === script.text ? "Saved" : "")}
        </span>
      </div>
      {problem && (
        <p role="alert" className="text-danger">
          {message(problem)}
        </p>
      )}
      <Suspense>
        <Editor label="Script" text={script.text} onChange={setText} />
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
