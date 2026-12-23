// A small code editor for TypeScript.

import { javascript } from "@codemirror/lang-javascript";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { EditorView } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { basicSetup } from "codemirror";
import { useEffect, useRef } from "react";

const look = EditorView.theme({
  "&": { fontSize: "13px" },
  "&.cm-focused": { outline: "none" },
  ".cm-gutters": { backgroundColor: "transparent", border: "none", color: "var(--color-muted)" },
  ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "var(--color-tint)" },
  ".cm-content": { fontFamily: "ui-monospace, Menlo, Consolas, monospace" },
});

const colors = HighlightStyle.define([
  { tag: tags.comment, color: "var(--color-muted)" },
  { tag: [tags.keyword, tags.modifier], color: "var(--color-elixir)" },
  { tag: [tags.string, tags.number, tags.bool], color: "var(--color-gold)" },
  { tag: [tags.typeName, tags.definition(tags.typeName)], color: "var(--color-accent-deep)" },
]);

/** Shows `text`, also when it changes, and tells what's typed. */
export function Editor({
  label,
  text,
  onChange,
}: {
  label: string;
  text: string;
  onChange?: (text: string) => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const editor = useRef<EditorView | null>(null);
  const shown = useRef(text);
  const changed = useRef(onChange);
  useEffect(() => {
    changed.current = onChange;
  }, [onChange]);
  useEffect(() => {
    if (!box.current) return;
    const view = new EditorView({
      doc: shown.current,
      parent: box.current,
      extensions: [
        basicSetup,
        javascript({ typescript: true }),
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
  }, [label]);
  useEffect(() => {
    if (text === shown.current) return;
    shown.current = text;
    const view = editor.current;
    view?.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
  }, [text]);
  return <div ref={box} className="overflow-hidden rounded-lg border border-line bg-field" />;
}
