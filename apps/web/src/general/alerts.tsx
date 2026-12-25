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
import { Choice, Row, Switch, TimeField, field } from "../ui/controls";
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
  if (!data) return null;
  const { target, when } = data;
  const set = (change: Partial<When>) => saveWhen.mutate({ body: { ...when, ...change } });
  if (!target) {
    return (
      <Card title="Alerts">
        <TargetForm onSaved={onSuccess} />
      </Card>
    );
  }
  return (
    <Card title="Alerts">
      <div className="flex min-h-11 items-center justify-between gap-3">
        {KINDS[target].name}
        <Button onClick={() => remove.mutateAsync({}).catch(() => {})}>Disconnect</Button>
      </div>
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
      {target === "telegram" && (
        <Row label="Remote control">
          <Switch checked={when.remote} onChange={(remote) => set({ remote })} />
        </Row>
      )}
      <Problem error={saveWhen.error ?? remove.error} />
    </Card>
  );
}

function TargetForm({ onSaved }: { onSaved: (shown: Shown) => void }) {
  const [kind, setKind] = useState<Kind>("discord");
  const save = useMutation({ ...saveTargetMutation(), onSuccess: onSaved });
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const values = Object.fromEntries(new FormData(event.currentTarget));
    save.mutate({ body: { kind, ...values } as Target });
  };
  return (
    <form onSubmit={submit} className="grid gap-2.5">
      <Choice
        label="Send to"
        value={kind}
        options={Object.entries(KINDS).map(([value, { name }]) => ({ value, label: name }))}
        onChange={(next) => {
          save.reset();
          setKind(next as Kind);
        }}
      />
      {KINDS[kind].fields.map(({ key, label }) => (
        <input
          key={`${kind}-${key}`}
          name={key}
          aria-label={label}
          placeholder={label}
          autoComplete="off"
          spellCheck={false}
          required
          className={field}
        />
      ))}
      <button
        type="submit"
        disabled={save.isPending}
        className={`${buttonClass("primary")} justify-self-start`}
      >
        {save.isPending ? "Sending a test" : "Connect"}
      </button>
      <Problem error={save.error} />
    </form>
  );
}
