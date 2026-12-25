// Where alerts go and when. The server never sends addresses or tokens back.

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { type FormEvent, useState } from "react";
import type { Connected, Kind, Shown, Target, When } from "../generated";
import {
  addTargetMutation,
  alertsOptions,
  changeTargetMutation,
  removeTargetMutation,
  saveWhenMutation,
} from "../generated/@tanstack/react-query.gen";
import { Button, buttonClass } from "../ui/button";
import { Card } from "../ui/card";
import { DeleteButton } from "../ui/confirm";
import { Add, Choice, Row, Switch, TextField, TimeField, field } from "../ui/controls";
import { Problem } from "../ui/problem";
import { Waiting } from "../ui/waiting";

const KINDS: Record<Kind, { name: string; fields: { key: string; label: string }[] }> = {
  discord: { name: "Discord channel", fields: [{ key: "webhook", label: "Webhook URL" }] },
  discord_bot: {
    name: "Discord bot",
    fields: [
      { key: "token", label: "Bot token" },
      { key: "user", label: "Your user ID" },
    ],
  },
  telegram: {
    name: "Telegram",
    fields: [
      { key: "token", label: "Bot token" },
      { key: "chat", label: "Chat ID" },
    ],
  },
  ntfy: { name: "ntfy", fields: [{ key: "url", label: "Topic URL" }] },
};
const OPTIONS = Object.entries(KINDS).map(([value, { name }]) => ({ value, label: name }));

const GUIDE = "https://github.com/byzeni/castellan/blob/main/docs/alerts.md";

const EVENING = 20 * 60;

export function Alerts() {
  const queries = useQueryClient();
  const { queryKey } = alertsOptions();
  const { data, error } = useQuery(alertsOptions());
  const onSuccess = (shown: Shown) => queries.setQueryData(queryKey, shown);
  const saveWhen = useMutation({ ...saveWhenMutation(), onSuccess });
  const [adding, setAdding] = useState<Kind | null>(null);
  if (!data) {
    return (
      <Card title="Alerts">
        <Waiting error={error} />
      </Card>
    );
  }
  const { targets, when } = data;
  const set = (change: Partial<When>) => saveWhen.mutate({ body: { ...when, ...change } });
  const saved = (shown: Shown) => {
    onSuccess(shown);
    setAdding(null);
  };
  if (!targets.length) {
    const kind = adding ?? "discord";
    return (
      <Card title="Alerts">
        <Choice
          label="Send to"
          value={kind}
          options={OPTIONS}
          onChange={(next) => setAdding(next as Kind)}
        />
        <TargetForm key={kind} kind={kind} onSaved={saved} />
      </Card>
    );
  }
  return (
    <Card title="Alerts">
      {targets.map((target) => (
        <Connection key={target.id} target={target} onSaved={onSuccess} />
      ))}
      {adding ? (
        <div className="border-b border-line py-3">
          <h3>{KINDS[adding].name}</h3>
          <TargetForm key={adding} kind={adding} onSaved={saved} onCancel={() => setAdding(null)} />
        </div>
      ) : (
        <Add label="Add another" options={OPTIONS} onAdd={(kind) => setAdding(kind as Kind)} />
      )}
      <Row label="Problems and crashes">
        <Switch checked={when.problems} onChange={(problems) => set({ problems })} />
      </Row>
      <Row label="Limit reached">
        <Switch checked={when.limits} onChange={(limits) => set({ limits })} />
      </Row>
      <Row label="Daily summary">
        <Switch
          checked={when.summary !== null}
          onChange={(on) => set({ summary: on ? EVENING : null })}
        />
      </Row>
      {when.summary !== null && (
        <Row label="At">
          <TimeField label="At" value={when.summary} onChange={(summary) => set({ summary })} />
        </Row>
      )}
      <Problem error={saveWhen.error} />
    </Card>
  );
}

/** Somewhere alerts go, with the name the user gave it. */
function Connection({
  target: { id, name, kind, remote },
  onSaved,
}: {
  target: Connected;
  onSaved: (shown: Shown) => void;
}) {
  const change = useMutation({ ...changeTargetMutation(), onSuccess: onSaved });
  const remove = useMutation({ ...removeTargetMutation(), onSuccess: onSaved });
  const save = (next: { name?: string; remote?: boolean }) =>
    change.mutate({ path: { id }, body: { name, remote: remote ?? false, ...next } });
  return (
    <div className="border-b border-line py-1.5">
      <div className="flex min-h-11 flex-wrap items-center gap-x-3 gap-y-1.5">
        <span className="w-32 shrink-0 max-sm:w-full">{KINDS[kind].name}</span>
        <span className="min-w-0 flex-1">
          <TextField
            label={`Name of ${name}`}
            value={name}
            maxLength={40}
            onChange={(next) => save({ name: next })}
          />
        </span>
        <DeleteButton name={name} label="Remove" onDelete={() => remove.mutate({ path: { id } })} />
      </div>
      {remote !== null && (
        <Row label="Control bots from there">
          <Switch checked={remote} onChange={(next) => save({ remote: next })} />
        </Row>
      )}
      <Problem error={change.error ?? remove.error} />
    </div>
  );
}

function TargetForm({
  kind,
  onSaved,
  onCancel,
}: {
  kind: Kind;
  onSaved: (shown: Shown) => void;
  onCancel?: () => void;
}) {
  const save = useMutation({ ...addTargetMutation(), onSuccess: onSaved });
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const values = Object.fromEntries(new FormData(event.currentTarget));
    save.mutate({ body: { kind, ...values } as Target });
  };
  return (
    <form onSubmit={submit} className="mt-2.5 grid gap-2.5">
      {KINDS[kind].fields.map(({ key, label }) => (
        <input
          key={key}
          name={key}
          aria-label={label}
          placeholder={label}
          autoComplete="off"
          spellCheck={false}
          required
          className={field}
        />
      ))}
      <div className="flex flex-wrap items-center gap-2">
        <button type="submit" disabled={save.isPending} className={buttonClass("primary")}>
          {save.isPending ? "Sending a test" : "Connect"}
        </button>
        {onCancel && <Button onClick={onCancel}>Cancel</Button>}
        <a
          href={GUIDE}
          target="_blank"
          rel="noreferrer"
          className="ml-auto text-muted underline hover:text-fg"
        >
          Where to find these
        </a>
      </div>
      <Problem error={save.error} />
    </form>
  );
}
