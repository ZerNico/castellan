// Asks for the password, if the server has one.

import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { type FormEvent, type ReactNode, useEffect } from "react";
import { listen } from "./events";
import { client } from "./generated/client.gen";
import { loginMutation, sessionOptions } from "./generated/@tanstack/react-query.gen";
import { message } from "./settings";
import { buttonClass } from "./ui/button";
import { Waiting } from "./ui/waiting";

const { queryKey } = sessionOptions();
/** How long to wait before asking again, in ms. */
const AGAIN = 2000;

export function Login({ children }: { children: ReactNode }) {
  const queries = useQueryClient();
  const { data, failureCount } = useQuery({ ...sessionOptions(), retry: true, retryDelay: AGAIN });

  useEffect(() => {
    // The session can end while the page is open.
    const notice = (response: Response) => {
      if (response.status === 401) queries.setQueryData(queryKey, "out");
      return response;
    };
    const id = client.interceptors.response.use(notice);
    return () => client.interceptors.response.eject(id);
  }, [queries]);
  useEffect(() => (data === "in" ? listen(queries) : undefined), [data, queries]);

  if (!data) {
    return (
      <Waiting problem={failureCount ? "Castellan doesn't answer, trying again" : undefined} />
    );
  }
  return data === "in" ? children : <Form onLogin={() => queries.setQueryData(queryKey, "in")} />;
}

function Form({ onLogin }: { onLogin: () => void }) {
  const login = useMutation({ ...loginMutation(), onSuccess: onLogin });
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const password = new FormData(event.currentTarget).get("password");
    if (typeof password === "string") login.mutate({ body: { password } });
  };
  return (
    <form onSubmit={submit} className="mx-auto grid min-h-dvh max-w-72 content-center gap-3 p-4">
      <img src="/icon.svg" alt="" className="size-14" />
      <h1 className="text-lg font-semibold">Castellan</h1>
      <input
        name="password"
        type="password"
        aria-label="Password"
        placeholder="Password"
        autoComplete="current-password"
        required
        className="h-11 rounded-lg border border-line bg-field px-3 text-base"
      />
      <button type="submit" disabled={login.isPending} className={buttonClass("primary")}>
        Log in
      </button>
      {login.error && (
        <p role="alert" className="text-danger">
          {message(login.error)}
        </p>
      )}
    </form>
  );
}
