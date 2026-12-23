// A small code editor for TypeScript.

import { indentWithTab } from "@codemirror/commands";
import { javascript } from "@codemirror/lang-javascript";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { EditorView, keymap } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { basicSetup } from "codemirror";
import { useEffect, useRef } from "react";
import { language } from "./language";

const look = EditorView.theme({
  "&": { fontSize: "13px" },
  "&.cm-focused": { outline: "none" },
  ".cm-gutters": { backgroundColor: "transparent", border: "none", color: "var(--color-muted)" },
  ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "var(--color-tint)" },
  ".cm-tooltip": {
    backgroundColor: "var(--color-card)",
    color: "var(--color-fg)",
    border: "1px solid var(--color-line)",
    borderRadius: "8px",
    overflow: "hidden",
  },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li": { padding: "3px 8px" },
  ".cm-tooltip.cm-tooltip-autocomplete > ul > li[aria-selected]": {
    backgroundColor: "var(--color-tint)",
    color: "var(--color-fg)",
  },
  ".cm-info": { padding: "6px 10px", maxWidth: "min(30rem, 80vw)" },
  ".cm-info code": { whiteSpace: "pre-wrap", fontSize: "12px" },
  ".cm-info p": { marginTop: "4px", color: "var(--color-muted)" },
  ".cm-unused": { opacity: "0.55" },
  ".cm-content, .cm-gutter": { minHeight: "14rem" },
  ".cm-content": { fontFamily: "ui-monospace, Menlo, Consolas, monospace" },
});

const colors = HighlightStyle.define([
  { tag: tags.comment, color: "var(--color-muted)" },
  { tag: [tags.keyword, tags.modifier], color: "var(--color-elixir)" },
  { tag: [tags.string, tags.number, tags.bool], color: "var(--color-gold)" },
  { tag: [tags.typeName, tags.definition(tags.typeName)], color: "var(--color-accent-deep)" },
]);

/**
 * Shows `text`, also when it changes, and tells what's typed. With `types` it's checked
 * against them, and `onProblem` gets the first mistake.
 */
export function Editor({
  label,
  text,
  onChange,
  types,
  onProblem,
}: {
  label: string;
  text: string;
  onChange?: (text: string) => void;
  types?: string;
  onProblem?: (problem: string | null) => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const editor = useRef<EditorView | null>(null);
  const shown = useRef(text);
  const changed = useRef(onChange);
  const told = useRef(onProblem);
  useEffect(() => {
    changed.current = onChange;
    told.current = onProblem;
  }, [onChange, onProblem]);
  useEffect(() => {
    if (!box.current) return;
    const view = new EditorView({
      doc: shown.current,
      parent: box.current,
      extensions: [
        basicSetup,
        javascript({ typescript: true }),
        // Escape and then Tab leaves the editor.
        keymap.of([indentWithTab]),
        types ? language(types, (problem) => told.current?.(problem)) : [],
        look,
        syntaxHighlighting(colors),
        EditorView.lineWrapping,
        EditorView.contentAttributes.of({ "aria-label": label }),
        EditorView.editable.of(Boolean(changed.current)),
        EditorView.updateListener.of((update) => {
          const typed = update.state.doc.toString();
          if (update.docChanged && typed !== shown.current) {
            shown.current = typed;
            changed.current?.(typed);
          }
        }),
      ],
    });
    editor.current = view;
    return () => {
      editor.current = null;
      view.destroy();
    };
  }, [label, types]);
  useEffect(() => {
    if (text === shown.current) return;
    shown.current = text;
    const view = editor.current;
    view?.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
  }, [text]);
  return <div ref={box} className="overflow-hidden rounded-lg border border-line bg-field" />;
}
