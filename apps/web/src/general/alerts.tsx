// Where alerts go and when. The server never sends the address or token back.

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { type FormEvent, useState } from "react";
import type { Kind, Shown, Target, When } from "../generated";
import {
  alertsOptions,
  removeTargetMutation,
  saveTargetMutation,
  saveWhenMutation,
} from "../generated/@tanstack/react-query.gen";
import { Button, buttonClass } from "../ui/button";
import { Card } from "../ui/card";
import { Add, Choice, Row, Switch, TimeField, field } from "../ui/controls";
import { Problem } from "../ui/problem";

const KINDS: Record<Kind, { name: string; fields: { key: string; label: string }[] }> = {
  discord: { name: "Discord", fields: [{ key: "webhook", label: "Webhook URL" }] },
  telegram: {
    name: "Telegram",
    fields: [
      { key: "token", label: "Bot token" },
      { key: "chat", label: "Chat ID" },
    ],
  },
  ntfy: { name: "ntfy", fields: [{ key: "url", label: "Topic URL" }] },
};

const EVENING = 20 * 60;

export function Alerts() {
  const queries = useQueryClient();
  const { queryKey } = alertsOptions();
  const { data } = useQuery(alertsOptions());
  const onSuccess = (shown: Shown) => queries.setQueryData(queryKey, shown);
  const saveWhen = useMutation({ ...saveWhenMutation(), onSuccess });
  const remove = useMutation({ ...removeTargetMutation(), onSuccess });
  const [adding, setAdding] = useState<Kind | null>(null);
  if (!data) return null;
  const { targets, when } = data;
  const set = (change: Partial<When>) => saveWhen.mutate({ body: { ...when, ...change } });
  const left = Object.keys(KINDS).filter((kind) => !targets.includes(kind as Kind)) as Kind[];
  const saved = (shown: Shown) => {
    onSuccess(shown);
    setAdding(null);
  };
  if (!targets.length) {
    return (
      <Card title="Alerts">
        <Choice
          label="Send to"
          value={adding ?? "discord"}
          options={left.map(option)}
          onChange={(kind) => setAdding(kind as Kind)}
        />
        <TargetForm key={adding} kind={adding ?? "discord"} onSaved={saved} />
      </Card>
    );
  }
  return (
    <Card title="Alerts">
      {targets.map((kind) => (
        <div key={kind} className="border-b border-line">
          <div className="flex min-h-12 items-center justify-between gap-3">
            {KINDS[kind].name}
            <Button onClick={() => remove.mutateAsync({ path: { kind } }).catch(() => {})}>
              Disconnect
            </Button>
          </div>
          {kind === "telegram" && (
            <Row label="Control bots from this chat">
              <Switch checked={when.remote} onChange={(remote) => set({ remote })} />
            </Row>
          )}
        </div>
      ))}
      {adding ? (
        <div className="border-b border-line py-3">
          <h3>{KINDS[adding].name}</h3>
          <TargetForm key={adding} kind={adding} onSaved={saved} onCancel={() => setAdding(null)} />
        </div>
      ) : (
        <Add
          label="Add another"
          options={left.map(option)}
          onAdd={(kind) => setAdding(kind as Kind)}
        />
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
      <Problem error={saveWhen.error ?? remove.error} />
    </Card>
  );
}

const option = (kind: Kind) => ({ value: kind, label: KINDS[kind].name });

function TargetForm({
  kind,
  onSaved,
  onCancel,
}: {
  kind: Kind;
  onSaved: (shown: Shown) => void;
  onCancel?: () => void;
}) {
  const save = useMutation({ ...saveTargetMutation(), onSuccess: onSaved });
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
      <div className="flex gap-2">
        <button type="submit" disabled={save.isPending} className={buttonClass("primary")}>
          {save.isPending ? "Sending a test" : "Connect"}
        </button>
        {onCancel && <Button onClick={onCancel}>Cancel</Button>}
      </div>
      <Problem error={save.error} />
    </form>
  );
}
