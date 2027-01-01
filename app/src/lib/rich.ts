// Texts of the visual editor: from pieces to what the window shows, and back.
import type { Piece } from "./core";
import { t } from "./i18n.svelte";

type Text = Extract<Piece, { kind: "text" }>;
export type Chip = Extract<Piece, { kind: "math" | "code" }>;

/** What `read` needs of a node, so that the tests do not need a window. */
export interface Seen {
  nodeName: string;
  textContent: string | null;
  childNodes: ArrayLike<Seen>;
  dataset?: Record<string, string | undefined>;
  style?: { fontWeight: string; fontStyle: string };
}

/** The pieces that the user sees. */
export function read(root: Seen): Piece[] {
  const pieces: Piece[] = [];
  const add = (text: string, bold: boolean, italic: boolean) => {
    // An empty line is a new paragraph.
    text.split(/\n[ \t]*\n\s*/).forEach((lines, index) => {
      if (index > 0) pieces.push({ kind: "paragraph" });
      if (lines) pieces.push({ kind: "text", text: lines, bold, italic });
    });
  };
  const walk = (node: Seen, bold: boolean, italic: boolean) => {
    for (const child of Array.from(node.childNodes)) {
      const { dataset, style } = child;
      if (child.nodeName === "#text") {
        add((child.textContent ?? "").replaceAll("\u200b", ""), bold, italic);
      } else if (dataset?.["code"] !== undefined) {
        const code = dataset["code"];
        // The user has not written it yet.
        if (/^#?\s*$/.test(code)) continue;
        pieces.push(
          dataset["kind"] === "math"
            ? { kind: "math", code, display: dataset["display"] === "1", bold, italic }
            : { kind: "code", code, bold, italic },
        );
      } else if (child.nodeName === "BR") {
        if (dataset?.["end"] === undefined) pieces.push({ kind: "break" });
      } else {
        const name = child.nodeName;
        // Some browsers make a block for each line.
        if ((name === "DIV" || name === "P") && pieces.length > 0) {
          pieces.push({ kind: "paragraph" });
        }
        const weight = style?.fontWeight ?? "";
        walk(
          child,
          name === "B" || name === "STRONG" || weight === "bold" || Number(weight) >= 600 || bold,
          name === "I" || name === "EM" || style?.fontStyle === "italic" || italic,
        );
      }
    }
  };
  walk(root, false, false);
  return pieces;
}

/** What the core would read of these pieces: the same text gives the same pieces. */
export function same(a: Piece[], b: Piece[]): boolean {
  const flat = (pieces: Piece[]) => {
    const all: Piece[] = [];
    for (const piece of pieces) {
      const last = all.at(-1);
      if (piece.kind === "text" && last?.kind === "text" && isAlike(piece, last)) {
        all[all.length - 1] = { ...last, text: last.text + piece.text };
      } else if (piece.kind !== "text" || piece.text) {
        all.push(piece);
      }
    }
    const texts = all.map((piece) =>
      piece.kind === "text" ? { ...piece, text: piece.text.replace(/[ \t\n]+/g, " ") } : piece,
    );
    return JSON.stringify(texts.map((piece) => Object.entries(piece).sort()));
  };
  return flat(a) === flat(b);
}
const isAlike = (a: Text, b: Text) => a.bold === b.bold && a.italic === b.italic;

export function chip(piece: Chip): HTMLElement {
  const element = document.createElement("span");
  element.className = `chip ${piece.kind}`;
  element.contentEditable = "false";
  element.dataset["kind"] = piece.kind;
  describe(element, piece);
  return element;
}

/** What a chip shows of the usual functions of the library. Null for the others. */
export function meaning(code: string): { icon: string; text: string; name?: string } | null {
  if (/^\/[/*]/.test(code)) {
    return { icon: "", text: code.replace(/^\/[/*]\s*|\s*\*\/$/g, "").trim(), name: "comment" };
  }
  const [, name = "", rest = ""] = /^#([\w-]+)([^]*)$/.exec(code) ?? [];
  const argument = /^\(([^()]*)\)$/.exec(rest)?.[1] ?? "";
  if (name === "h" || name === "v") return { icon: name === "h" ? "↔" : "↕", text: argument };
  const file = /^\(\s*"([^"]+)"/.exec(rest)?.[1];
  if ((name === "image" || name === "picture") && file) return { icon: "🖼", text: file };
  if (name === "multiple-symbol" && !rest) return { icon: "♣", text: "" };
  if (name === "name-field") return { icon: "✎", text: "", name };
  if (name === "student-code") return { icon: "▦", text: "", name };
  if (name === "answer-sheet") return { icon: "☑", text: "", name };
  return null;
}

export function describe(element: HTMLElement, piece: Chip) {
  element.dataset["code"] = piece.code;
  if (piece.kind === "math") element.dataset["display"] = piece.display ? "1" : "0";
  const known = piece.kind === "code" ? meaning(piece.code) : null;
  const label = known?.name && known.name !== "comment" ? t(`edit-chip-${known.name}`) : "";
  const text = known ? `${known.icon} ${known.text}${label}` : piece.code;
  const line = text.replace(/\s+/g, " ").trim();
  element.textContent = line.length > 60 ? `${line.slice(0, 59)}…` : line || "…";
  element.classList.toggle("comment", known?.name === "comment");
  element.title = piece.code;
}

/** Shows pieces in a field. */
export function render(root: HTMLElement, pieces: Piece[]) {
  const nodes = pieces.map((piece): Node => {
    switch (piece.kind) {
      case "break":
        return document.createElement("br");
      case "paragraph":
        return document.createTextNode("\n\n");
      default: {
        let node: Node =
          piece.kind === "text" ? document.createTextNode(piece.text) : chip(piece);
        for (const name of [piece.italic && "i", piece.bold && "b"]) {
          if (!name) continue;
          const element = document.createElement(name);
          element.append(node);
          node = element;
        }
        return node;
      }
    }
  });
  root.replaceChildren(...nodes);
  end(root);
}

/** The browsers need something after the last line to show that it is empty, and
 * after a chip to write there. */
export function end(root: HTMLElement) {
  const marks = [...root.querySelectorAll<HTMLElement>("br[data-end]")];
  const last = root.lastChild;
  if (marks.length === 1 && marks[0] === last) return;
  marks.forEach((mark) => mark.remove());
  const mark = document.createElement("br");
  mark.dataset["end"] = "";
  root.append(mark);
}

/** Names that are not taken: "question-1", "question-2"… */
export function freeName(base: string, taken: string[]): string {
  const start = base.replace(/-\d+$/, "");
  for (let number = 1; ; number++) {
    const name = `${start}-${number}`;
    if (!taken.includes(name)) return name;
  }
}
