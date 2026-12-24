import { message } from "../settings";

/** Why something didn't work, if it didn't. */
export function Problem({ error }: { error: unknown }) {
  if (!error) return null;
  return (
    <p role="alert" className="break-words text-danger">
      {message(error)}
    </p>
  );
}
