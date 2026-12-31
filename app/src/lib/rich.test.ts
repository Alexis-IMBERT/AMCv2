import { describe, expect, test } from "vitest";
import type { Piece } from "./core";
import { freeName, meaning, read, same, type Seen } from "./rich";

const node = (nodeName: string, childNodes: Seen[], more: Partial<Seen> = {}): Seen => ({
  nodeName,
  childNodes,
  textContent: childNodes.map((child) => child.textContent).join(""),
  ...more,
});
const text = (textContent: string): Seen => ({ nodeName: "#text", childNodes: [], textContent });
const field = (...children: Seen[]) => read(node("DIV", children));
const piece = (text: string, bold = false, italic = false): Piece => ({
  kind: "text",
  text,
  bold,
  italic,
});

describe("what a field shows", () => {
  test("styles", () => {
    const span = node("SPAN", [text("d")], { style: { fontWeight: "700", fontStyle: "italic" } });
    expect(field(text("a "), node("B", [text("b"), node("I", [text("c")])]), span)).toEqual([
      piece("a "),
      piece("b", true),
      piece("c", true, true),
      piece("d", true, true),
    ]);
  });

  test("lines", () => {
    const end = node("BR", [], { dataset: { end: "" } });
    expect(field(text("a\n\nb"), node("BR", []), text("c\u200b"), end)).toEqual([
      piece("a"),
      { kind: "paragraph" },
      piece("b"),
      { kind: "break" },
      piece("c"),
    ]);
    // As some browsers write them.
    expect(field(text("a"), node("DIV", [text("b")]))).toEqual([
      piece("a"),
      { kind: "paragraph" },
      piece("b"),
    ]);
  });

  test("formulas and code", () => {
    const chip = (dataset: Record<string, string>) => node("SPAN", [text("shown")], { dataset });
    expect(
      field(chip({ kind: "math", code: "x^2", display: "1" }), chip({ kind: "code", code: "#v(1em)" })),
    ).toEqual([
      { kind: "math", code: "x^2", display: true, bold: false, italic: false },
      { kind: "code", code: "#v(1em)", bold: false, italic: false },
    ]);
    // Not written yet.
    expect(field(chip({ kind: "math", code: " " }), chip({ kind: "code", code: "#" }))).toEqual([]);
  });
});

test("the same text in other pieces", () => {
  expect(same([piece("a "), piece("b")], [piece("a  b"), piece("")])).toBe(true);
  expect(same([piece("a", true)], [piece("a")])).toBe(false);
  expect(same([piece("a")], [piece("a"), { kind: "break" }])).toBe(false);
  // The order of the keys is that of the core, or of this window.
  const other = { bold: false, italic: false, text: "a", kind: "text" } as Piece;
  expect(same([other], [piece("a")])).toBe(true);
});

test("names", () => {
  expect(freeName("question", [])).toBe("question-1");
  expect(freeName("question-1", ["question-1", "question-3"])).toBe("question-2");
});

test("the usual functions", () => {
  const shown = (code: string) => {
    const found = meaning(code);
    return found && [found.icon, found.text, found.name].filter(Boolean).join(" ");
  };
  expect(shown("#v(0.5em)")).toBe("↕ 0.5em");
  expect(shown('#image("a (1).png", width: 5cm)')).toBe("🖼 a (1).png");
  expect(shown("#name-field(frame[Name])")).toBe("✎ name-field");
  expect(shown("// why ")).toBe("why comment");
  expect(shown("#other(1)")).toBeNull();
  expect(shown("#v")).toBe("↕");
});
