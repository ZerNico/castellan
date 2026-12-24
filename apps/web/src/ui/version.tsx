import { useQuery } from "@tanstack/react-query";
import { versionOptions } from "../generated/@tanstack/react-query.gen";

/** The server asks once a day. */
const AGAIN = 60 * 60_000;

/** Which version runs, and a link if there's a newer one. */
export function Version() {
  const { data } = useQuery({ ...versionOptions(), refetchInterval: AGAIN });
  if (!data) return null;
  const { own, newer } = data;
  return (
    <p className="text-muted">
      Castellan {own}
      {newer && (
        <>
          {", "}
          <a
            href={newer.url}
            target="_blank"
            rel="noreferrer"
            className="font-semibold text-accent-deep underline"
          >
            {newer.version.replace(/^v/, "")} is out
          </a>
        </>
      )}
    </p>
  );
}
