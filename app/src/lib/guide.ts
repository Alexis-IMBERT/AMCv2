// What the guide says on each screen. It shows itself once on each of them.
import type { Tab } from "./steps";

export type Screen = "home" | Tab;

/** Each name is that of a text, `guide-<screen>-<name>`, and of the element that
 * it is about, with the same `data-guide`. The first one is about the whole
 * screen. */
export const guides: Record<Screen, readonly string[]> = {
  home: ["start", "open", "new", "help"],
  overview: ["start", "steps", "next", "again"],
  subject: ["start", "source", "sheets", "make", "print", "settings", "next"],
  pages: ["start", "import", "filters", "list", "page", "verify"],
  marks: ["start", "compute", "strategy", "rounding"],
  students: ["start", "list", "associate", "check", "choice"],
  results: ["start", "export", "annotate"],
  mail: ["start", "steps"],
};

export const textOf = (screen: Screen, name: string) => `guide-${screen}-${name}`;

const KEY = "guide";
interface Stored {
  off: boolean;
  seen: string[];
}

function read(): Stored {
  try {
    const stored = JSON.parse(localStorage.getItem(KEY) ?? "null") as Partial<Stored> | null;
    return {
      off: stored?.off === true,
      seen: Array.isArray(stored?.seen) ? stored.seen : [],
    };
  } catch {
    return { off: false, seen: [] };
  }
}
function store(state: Stored) {
  try {
    localStorage.setItem(KEY, JSON.stringify(state));
  } catch {
    // The guide will show itself again.
  }
}

/** Whether the guide must show itself on a screen, which is then known. */
export function visit(screen: Screen): boolean {
  const { off, seen } = read();
  if (off || seen.includes(screen)) return false;
  store({ off, seen: [...seen, screen] });
  return true;
}

/** The guide does not show itself anymore. */
export const turnOff = () => store({ ...read(), off: true });

/** The guide shows itself again on all the other screens. */
export const restart = (screen: Screen) => store({ off: false, seen: [screen] });

interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** Where to put a bubble: below its target, else above it, else over its end. */
export function place(
  target: Box,
  bubble: { width: number; height: number },
  view: { width: number; height: number },
): { left: number; top: number } {
  const gap = 12;
  const within = (value: number, size: number, room: number) =>
    Math.max(gap, Math.min(value, room - size - gap));
  const below = target.bottom + gap;
  const above = target.top - gap - bubble.height;
  const top = below + bubble.height + gap <= view.height ? below : above >= gap ? above : below;
  return {
    left: within(target.left, bubble.width, view.width),
    top: within(top, bubble.height, view.height),
  };
}
