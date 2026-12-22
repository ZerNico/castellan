/** The part of an account's picture with its name, which can't be read as text. */
export function AccountName({ id }: { id: string }) {
  return (
    <span className="block h-6 w-36 shrink-0 overflow-hidden rounded bg-white">
      <img
        src={`/api/accounts/${id}/picture`}
        alt="Account"
        className="-mt-3.5 -ml-24 h-26 w-auto max-w-none"
      />
    </span>
  );
}
