// What the editor asks TypeScript, and what it does with the answers.

import {
  autocompletion,
  type Completion,
  type CompletionContext,
  type CompletionResult,
} from "@codemirror/autocomplete";
import { type Diagnostic, lintGutter, linter } from "@codemirror/lint";
import { type Extension, StateEffect, StateField } from "@codemirror/state";
import { hoverTooltip, showTooltip, type Tooltip, ViewPlugin } from "@codemirror/view";

/** Something to read about a piece of code. */
export type Info = { code: string; text: string; from: number; to: number };

export type Answers = {
  problems: { from: number; to: number; message: string; unused: boolean }[];
  completions: {
    /** Where what's replaced starts, if it isn't just the word. */
    from: number | null;
    entries: { name: string; kind: string; order: string }[];
  } | null;
  details: Info | null;
  hover: Info | null;
  call: Info | null;
};

type Question =
  | { what: "problems" }
  | { what: "completions" | "hover" | "call"; at: number }
  | { what: "details"; at: number; name: string };

export type Ask = Question & { text: string; types: string };

export type Reply = { id: number; is: Answers[keyof Answers] };

let worker: Worker | undefined;
let asked = 0;
const waiting = new Map<number, (is: Reply["is"]) => void>();

function ask<Q extends Question>(question: Q, text: string, types: string) {
  if (!worker) {
    worker = new Worker(new URL("./language.worker.ts", import.meta.url), { type: "module" });
    worker.addEventListener("message", ({ data }: MessageEvent<Reply>) => {
      waiting.get(data.id)?.(data.is);
      waiting.delete(data.id);
    });
  }
  asked += 1;
  const id = asked;
  const answer = new Promise<Answers[Q["what"]] | null>((resolve) => {
    waiting.set(id, (is) => resolve(is as Answers[Q["what"]] | null));
  });
  worker.postMessage({ ...question, id, text, types });
  return answer;
}

/** How long typing has to stop for looking at a call. */
const REST = 120;

const ICONS: Record<string, string> = {
  method: "method",
  property: "property",
  getter: "property",
  function: "function",
  "local function": "function",
  const: "constant",
  let: "variable",
  var: "variable",
  parameter: "variable",
  interface: "interface",
  type: "type",
  keyword: "keyword",
  string: "text",
};

function show({ code, text }: Info) {
  const box = document.createElement("div");
  box.className = "cm-info";
  const top = box.appendChild(document.createElement("code"));
  top.textContent = code;
  if (text) box.appendChild(document.createElement("p")).textContent = text;
  return box;
}

const setCall = StateEffect.define<Tooltip | null>();

const callTooltip = StateField.define<Tooltip | null>({
  create: () => null,
  update(now, transaction) {
    for (const effect of transaction.effects) if (effect.is(setCall)) return effect.value;
    return now && transaction.docChanged
      ? { ...now, pos: transaction.changes.mapPos(now.pos) }
      : now;
  },
  provide: (field) => showTooltip.from(field),
});

/** Underlines mistakes, suggests what fits, and explains what's under the mouse. */
export function language(types: string, onProblems: (first: string | null) => void): Extension {
  const complete = async (context: CompletionContext): Promise<CompletionResult | null> => {
    const word = context.matchBefore(/[\w$]*/);
    const before = context.state.sliceDoc(Math.max(0, context.pos - 1), context.pos);
    if (!context.explicit && !/[\w$."']/.test(before)) return null;
    const text = context.state.doc.toString();
    const at = context.pos;
    const found = await ask({ what: "completions", at }, text, types);
    if (!found?.entries.length) return null;
    const options = found.entries.map(({ name, kind, order }): Completion => {
      const info = async () => {
        const about = await ask({ what: "details", at, name }, text, types);
        return about && show(about);
      };
      // What scripts are made for comes before everything the language has.
      const option = { label: name, type: ICONS[kind] ?? "variable", boost: 20 - Number(order) };
      return kind === "string" ? option : { ...option, info };
    });
    return { from: found.from ?? word?.from ?? at, options, validFor: /^[\w$ .']*$/ };
  };

  const check = linter(
    async (view) => {
      const { doc } = view.state;
      const found = (await ask({ what: "problems" }, doc.toString(), types)) ?? [];
      const first = found.find((one) => !one.unused);
      if (view.state.doc === doc) {
        onProblems(first ? `Line ${doc.lineAt(first.from).number}: ${first.message}` : null);
      }
      return found.map(({ from, to, message, unused }): Diagnostic => ({
        from,
        to,
        message,
        severity: unused ? "hint" : "error",
        ...(unused && { markClass: "cm-unused" }),
      }));
    },
    { delay: 300 },
  );

  const hover = hoverTooltip(async (view, at) => {
    const about = await ask({ what: "hover", at }, view.state.doc.toString(), types);
    return (
      about && { pos: about.from, end: about.to, above: true, create: () => ({ dom: show(about) }) }
    );
  });

  // Which arguments a call takes, while they're typed.
  const calls = ViewPlugin.define((view) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const look = async () => {
      const { doc, selection } = view.state;
      const at = selection.main.head;
      const about = view.hasFocus ? await ask({ what: "call", at }, doc.toString(), types) : null;
      if (view.state.doc !== doc || view.state.selection.main.head !== at) return;
      if (!about && !view.state.field(callTooltip)) return;
      const tooltip = about && {
        pos: about.from,
        above: true,
        create: () => ({ dom: show(about) }),
      };
      view.dispatch({ effects: setCall.of(tooltip) });
    };
    return {
      update({ docChanged, selectionSet, focusChanged }) {
        if (!docChanged && !selectionSet && !focusChanged) return;
        clearTimeout(timer);
        timer = setTimeout(() => void look(), REST);
      },
      destroy: () => clearTimeout(timer),
    };
  });

  return [autocompletion({ override: [complete] }), check, lintGutter(), hover, callTooltip, calls];
}
