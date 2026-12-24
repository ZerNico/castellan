import { useMutation, useQueryClient } from "@tanstack/react-query";
import { findAccountsMutation, settingsOptions } from "../generated/@tanstack/react-query.gen";

/** Looks up who is signed in. The game is opened for that, and it takes some seconds. */
export function useFindAccounts(serial: string) {
  const queries = useQueryClient();
  return useMutation({
    ...findAccountsMutation({ path: { serial } }),
    onSuccess: () => queries.invalidateQueries({ queryKey: settingsOptions().queryKey }),
  });
}
