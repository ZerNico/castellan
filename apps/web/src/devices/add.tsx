// Connects devices: emulators on this computer, or anything by its address.

import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { FormEvent } from "react";
import {
  connectMutation,
  devicesOptions,
  findDevicesMutation,
} from "../generated/@tanstack/react-query.gen";
import { message } from "../settings";
import { Button } from "../ui/button";
import { Card } from "../ui/card";
import { field } from "../ui/controls";

export function AddDevice() {
  const queries = useQueryClient();
  const onSuccess = () => queries.invalidateQueries({ queryKey: devicesOptions().queryKey });
  const find = useMutation({ ...findDevicesMutation(), onSuccess });
  const connect = useMutation({ ...connectMutation(), onSuccess });
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    find.reset();
    const address = new FormData(event.currentTarget).get("address");
    if (typeof address === "string") connect.mutate({ body: { address } });
  };
  const error = connect.error ?? find.error;
  return (
    <Card title="Add a device">
      <Button
        onClick={() => {
          connect.reset();
          return find.mutateAsync({}).catch(() => {});
        }}
      >
        {find.isPending ? "Looking" : "Find emulators on this computer"}
      </Button>
      <form onSubmit={submit} className="mt-3 flex gap-2">
        <input
          name="address"
          required
          aria-label="Address"
          placeholder="Or an address, like 192.168.1.5:5555"
          autoComplete="off"
          spellCheck={false}
          className={`${field} min-w-0 flex-1`}
        />
        <Button type="submit" disabled={connect.isPending}>
          Connect
        </Button>
      </form>
      {find.data !== undefined && (
        <p className="mt-2 text-muted">{find.data ? `Found ${find.data}` : "No new ones found"}</p>
      )}
      {error && (
        <p role="alert" className="mt-2 text-danger">
          {message(error)}
        </p>
      )}
    </Card>
  );
}
