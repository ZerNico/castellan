// Attack scripts: which one, its code, and what it can use.

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate, useParams } from "@tanstack/react-router";
import { CodeXmlIcon } from "lucide-react";
import { lazy, Suspense, useEffect, useState } from "react";
import type { Script, Template, Types, Village } from "../generated";
import {
  addScriptMutation,
  checkScriptMutation,
  scriptTypesOptions,
  settingsOptions,
} from "../generated/@tanstack/react-query.gen";
import { useScriptDraft, useSettings } from "../settings";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { DeleteButton } from "../ui/confirm";
import { Add, Choice, TextField } from "../ui/controls";
import { Empty } from "../ui/empty";
import { Option } from "../ui/option";
import { Problem } from "../ui/problem";
import { Waiting } from "../ui/waiting";
import { Trial } from "./trial";

// Large, and only needed here.
const Editor = lazy(() => import("./editor").then((module) => ({ default: module.Editor })));

const VILLAGES: { village: Village; title: string }[] = [
  { village: "home", title: "Home village" },
  { village: "builder", title: "Builder Base" },
];

/** What a new one starts as. */
const TEMPLATES: { template: Template; title: string }[] = [
  { template: "example", title: "Example" },
  { template: "electro_dragons", title: "Electro Dragons" },
];

/** How long after typing the script is checked, in ms. */
const REST = 600;

export function ScriptsPage() {
  const { id } = useParams({ strict: false });
  const { settings, error } = useSettings();
  const queries = useQueryClient();
  const navigate = useNavigate();
  const add = useMutation(addScriptMutation());
  if (!settings) return <Waiting error={error} />;
  const { scripts } = settings;
  const script = scripts.find((one) => one.id === id) ?? scripts[0];
  /** One that isn't taken. */
  const free = (village: Village, template: Template) => {
    const taken = scripts.filter((one) => one.village === village).map((one) => one.name);
    const title = TEMPLATES.find((one) => one.template === template)?.title;
    const numbered = (count: number) => {
      if (template === "example") return `Script ${count}`;
      return count === 1 ? `${title}` : `${title} ${count}`;
    };
    let count = 1;
    while (taken.includes(numbered(count))) count += 1;
    return numbered(count);
  };
  const create = async (village: Village, template: Template = "example") => {
    try {
      const made = await add.mutateAsync({
        body: { name: free(village, template), village, template },
      });
      await queries.invalidateQueries({ queryKey: settingsOptions().queryKey });
      await navigate({ to: "/scripts/$id", params: { id: made.id } });
    } catch {
      // It's shown below.
    }
  };
  if (!scripts.length) {
    return (
      <Empty
        picture={<CodeXmlIcon />}
        title="No scripts yet"
        about="Plan your own attacks in TypeScript, or start with one of these"
      >
        <div className="grid w-full gap-2.5">
          <Option
            title="Electro Dragons"
            about="A ready attack for the home village"
            onClick={() => void create("home", "electro_dragons")}
          />
          <Option
            title="Example"
            about="A simple attack to change"
            onClick={() => void create("home")}
          />
          <Option
            title="Builder Base"
            about="A simple attack for there"
            onClick={() => void create("builder")}
          />
        </div>
        <Problem error={add.error} />
      </Empty>
    );
  }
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
          label="New"
          options={[
            ...TEMPLATES.map((one) => ({ value: one.template, label: one.title })),
            { value: "builder", label: "Builder Base" },
          ]}
          onAdd={(value) => {
            const start = TEMPLATES.find((one) => one.template === value);
            void create(start ? "home" : "builder", start?.template);
          }}
        />
      </div>
      <nav
        aria-label="Scripts"
        // It stays in view, and scrolls by itself if there are many.
        className="sticky top-18 grid max-h-[calc(100dvh-5.5rem)] gap-5 overflow-y-auto max-md:hidden"
      >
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
            {/* In line with the names above it. */}
            <div className="px-2.5">
              {village === "home" ? (
                <Add
                  label="New script"
                  options={TEMPLATES.map((one) => ({ value: one.template, label: one.title }))}
                  onAdd={(value) => {
                    const start = TEMPLATES.find((one) => one.template === value);
                    void create(village, start?.template);
                  }}
                />
              ) : (
                <button
                  type="button"
                  onClick={() => void create(village)}
                  className="h-11 rounded font-semibold text-accent-deep"
                >
                  New script
                </button>
              )}
            </div>
          </section>
        ))}
      </nav>
      <div className="grid min-w-0 grid-cols-[minmax(0,1fr)] gap-3">
        <Problem error={add.error} />
        {script && <Open key={script.id} script={script} />}
      </div>
    </div>
  );
}

function Open({ script }: { script: Script }) {
  const { id, village } = script;
  const navigate = useNavigate();
  const { removeScript } = useSettings();
  const { name, text, saved, problem, change, retry, drop } = useScriptDraft(script);
  const check = useMutation(checkScriptMutation());
  const { data: types } = useQuery(scriptTypesOptions({ path: { village } }));
  const [wrong, setWrong] = useState<string | null>(null);

  const { mutate: look } = check;
  useEffect(() => {
    const timer = setTimeout(() => look({ body: { text } }), REST);
    return () => clearTimeout(timer);
  }, [text, look]);

  const remove = async () => {
    const keep = drop();
    try {
      await removeScript(id);
    } catch {
      // Why is told below the page.
      return keep();
    }
    await navigate({ to: "/scripts" });
  };
  const mistake = wrong ?? check.data?.mistake;
  return (
    <>
      <div className="flex flex-wrap items-center gap-2">
        <div className="min-w-40 flex-1 sm:max-w-64">
          <TextField label="Name" value={name} onChange={(next) => change({ name: next })} />
        </div>
        {/* If it's still used, it stays and says so. */}
        <DeleteButton name={name} onDelete={() => void remove()} />
        <span role="status" className="w-18 text-muted">
          {saved ? "Saved" : problem ? "Not saved" : "Saving"}
        </span>
        {problem !== null && <Button onClick={retry}>Try again</Button>}
      </div>
      <Suspense fallback={<Waiting />}>
        {types && (
          <Editor
            label="Script"
            text={text}
            onChange={(next) => change({ text: next })}
            types={named(types)}
            onProblem={setWrong}
          />
        )}
        {/* Always as high, so the page doesn't jump while typing. */}
        <p role="status" className="h-5 truncate text-danger" title={mistake ?? undefined}>
          {mistake}
        </p>
        {types && village === "home" && (
          <Trial
            text={text}
            names={[...(types.names["UnitName"] ?? []), ...(types.names["SpellName"] ?? [])]}
          />
        )}
        {types && (
          <Card title="Script reference">
            <div className="max-h-96 overflow-y-auto">
              <Editor label="Script reference" text={types.text} />
            </div>
          </Card>
        )}
      </Suspense>
    </>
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
