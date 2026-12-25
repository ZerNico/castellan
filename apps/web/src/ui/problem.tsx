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

/** The same below a small button, over what's there. The button's parent has to be `relative`. */
export function Failed({ error }: { error: unknown }) {
  if (!error) return null;
  return (
    <div className="absolute top-full right-0 z-20 mt-2 w-60 rounded-lg border border-line bg-card p-3 shadow-lg">
      <Problem error={error} />
    </div>
  );
}
