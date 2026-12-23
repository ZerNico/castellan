// TypeScript for the script editor. It's large and can be slow, so it runs on its own.

import ts from "ts-browser";
import type { Answers, Ask, Info, Reply } from "./language";

const SCRIPT = "/script.ts";
const TYPES = "/battle.d.ts";
const FOLDER = "../../node_modules/ts-browser/lib/";

/** What the language itself has. No browser and no console, scripts run in neither. */
const LIBS = import.meta.glob<string>(
  "../../node_modules/ts-browser/lib/lib.{es5,es201*,es202[0-3]*,decorators*}.d.ts",
  { query: "?raw", import: "default", eager: true },
);

const files = new Map<string, { text: string; version: number }>();
for (const [path, text] of Object.entries(LIBS)) {
  files.set(path.replace(FOLDER, "/"), { text, version: 0 });
}

function put(name: string, text: string) {
  const file = files.get(name);
  if (file?.text !== text) files.set(name, { text, version: (file?.version ?? 0) + 1 });
}

const service = ts.createLanguageService({
  getCompilationSettings: () => ({
    target: ts.ScriptTarget.ES2023,
    lib: ["lib.es2023.d.ts"],
    types: [],
    strict: true,
    noEmit: true,
    // The bot only takes types away. This also refuses `await` outside of functions.
    erasableSyntaxOnly: true,
    module: ts.ModuleKind.CommonJS,
    moduleResolution: ts.ModuleResolutionKind.Bundler,
    moduleDetection: ts.ModuleDetectionKind.Force,
  }),
  getScriptFileNames: () => [SCRIPT, TYPES],
  getScriptVersion: (name) => String(files.get(name)?.version ?? 0),
  getScriptSnapshot: (name) => {
    const file = files.get(name);
    return file && ts.ScriptSnapshot.fromString(file.text);
  },
  getCurrentDirectory: () => "/",
  getDefaultLibFileName: () => "/lib.es2023.d.ts",
  fileExists: (name) => files.has(name),
  readFile: (name) => files.get(name)?.text,
});

const plain = (parts?: ts.SymbolDisplayPart[]) => ts.displayPartsToString(parts);

function problems(): Answers["problems"] {
  const all = [
    ...service.getSyntacticDiagnostics(SCRIPT),
    ...service.getSemanticDiagnostics(SCRIPT),
    ...service.getSuggestionDiagnostics(SCRIPT).filter((one) => one.reportsUnnecessary),
  ];
  return all.map(({ start = 0, length = 0, messageText, category }) => ({
    from: start,
    to: start + length,
    message: ts.flattenDiagnosticMessageText(messageText, "\n"),
    unused: category === ts.DiagnosticCategory.Suggestion,
  }));
}

function completions(at: number): Answers["completions"] {
  const found = service.getCompletionsAtPosition(SCRIPT, at, {
    includeCompletionsWithInsertText: false,
  });
  if (!found) return null;
  const span = found.optionalReplacementSpan ?? found.entries[0]?.replacementSpan;
  return {
    from: span?.start ?? null,
    entries: found.entries.map(({ name, kind, sortText }) => ({ name, kind, order: sortText })),
  };
}

function details({ at, name }: { at: number; name: string }): Info | null {
  const found = service.getCompletionEntryDetails(SCRIPT, at, name, {}, undefined, {}, undefined);
  return found
    ? { code: plain(found.displayParts), text: plain(found.documentation), from: at, to: at }
    : null;
}

function hover(at: number): Info | null {
  const found = service.getQuickInfoAtPosition(SCRIPT, at);
  if (!found) return null;
  const { start, length } = found.textSpan;
  return {
    code: plain(found.displayParts),
    text: plain(found.documentation),
    from: start,
    to: start + length,
  };
}

function call(at: number): Info | null {
  const found = service.getSignatureHelpItems(SCRIPT, at, undefined);
  const item = found?.items[found.selectedItemIndex];
  if (!found || !item) return null;
  const parameters = item.parameters.map((one) => plain(one.displayParts));
  const code = [
    plain(item.prefixDisplayParts),
    parameters.join(plain(item.separatorDisplayParts)),
    plain(item.suffixDisplayParts),
  ].join("");
  const { start } = found.applicableSpan;
  return { code, text: plain(item.documentation), from: start, to: start };
}

function answer(ask: Ask): Answers[Ask["what"]] {
  switch (ask.what) {
    case "problems":
      return problems();
    case "completions":
      return completions(ask.at);
    case "details":
      return details(ask);
    case "hover":
      return hover(ask.at);
    case "call":
      return call(ask.at);
  }
}

self.addEventListener("message", ({ data }: MessageEvent<Ask & { id: number }>) => {
  put(SCRIPT, data.text);
  put(TYPES, data.types);
  let is: Reply["is"] = null;
  try {
    is = answer(data);
  } catch (problem) {
    // Half-typed code can confuse it. The next question works again.
    console.error(problem);
  }
  self.postMessage({ id: data.id, is } satisfies Reply);
});
