// What to do if something doesn't work: a file with the log and pictures, to send along.

import { useMutation, useQuery } from "@tanstack/react-query";
import { ExternalLinkIcon } from "lucide-react";
import { useState } from "react";
import { packReport } from "../generated";
import { reportOptions } from "../generated/@tanstack/react-query.gen";
import { Button, buttonClass } from "../ui/button";
import { Card } from "../ui/card";
import { Row, Switch } from "../ui/controls";
import { saveFile } from "../ui/file";
import { Problem } from "../ui/problem";
import { Waiting } from "../ui/waiting";
import { Window } from "../ui/window";

const ISSUES = "https://github.com/byzeni/castellan/issues";

const when = new Intl.DateTimeFormat("en-GB", { dateStyle: "medium", timeStyle: "short" });

export function Help() {
  const [open, setOpen] = useState(false);
  return (
    <Card title="Help">
      <div className="flex flex-wrap items-center gap-2">
        <Button onClick={() => setOpen(true)}>Report a problem</Button>
        <a href={ISSUES} target="_blank" rel="noreferrer" className={buttonClass("plain")}>
          Issues on GitHub
          <ExternalLinkIcon aria-hidden="true" />
        </a>
      </div>
      {open && <Report onClose={() => setOpen(false)} />}
    </Card>
  );
}

function Report({ onClose }: { onClose: () => void }) {
  // Always the newest one, and it stays the same while the user looks at it.
  const { data, error } = useQuery({ ...reportOptions(), staleTime: Infinity, gcTime: 0 });
  const [without, setWithout] = useState<string[]>([]);
  const save = useMutation({
    mutationFn: async () => {
      const all = data?.pictures.map(({ name }) => name) ?? [];
      const pictures = all.filter((name) => !without.includes(name));
      const { data: file } = await packReport({
        body: { pictures },
        parseAs: "blob",
        throwOnError: true,
      });
      const day = new Date().toLocaleDateString("sv-SE");
      saveFile(`castellan-report-${day}.zip`, file, "application/zip");
    },
  });
  return (
    <Window title="Report a problem" onClose={onClose}>
      {data ? (
        <>
          <p className="mb-3 text-muted">
            A file with the log and the pictures of the last problems, to add to an issue on GitHub.
            Names are hidden where the bot knows them, so check the pictures first.
          </p>
          {data.pictures.map(({ name, at }) => (
            <div key={name} className="border-t border-line pb-3">
              <Row label={when.format(at)}>
                <Switch
                  checked={!without.includes(name)}
                  onChange={(on) =>
                    setWithout(on ? without.filter((one) => one !== name) : [...without, name])
                  }
                />
              </Row>
              <img
                src={`/api/report/${encodeURIComponent(name)}`}
                alt="What the game showed"
                loading="lazy"
                className={`aspect-video w-full rounded-lg bg-page object-contain transition-opacity ${without.includes(name) ? "opacity-30" : ""}`}
              />
            </div>
          ))}
          <h3 className="border-t border-line py-3 font-semibold">Log</h3>
          <pre className="h-60 shrink-0 overflow-auto rounded-lg bg-page p-3 text-xs">
            {data.log || "Nothing yet"}
          </pre>
          <div className="sticky -bottom-5 -mx-5 mt-3 -mb-5 flex items-center gap-3 border-t border-line bg-card px-5 py-3">
            <Button variant="primary" onClick={() => save.mutateAsync().catch(() => {})}>
              Save report
            </Button>
            {save.isSuccess && <span role="status">Saved</span>}
            <Problem error={save.error} />
          </div>
        </>
      ) : (
        <Waiting error={error} />
      )}
    </Window>
  );
}
