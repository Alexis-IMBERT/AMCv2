// Projects opened last on this computer.
const KEY = "recent-projects";
const LENGTH = 8;

export function recent(): string[] {
  try {
    const stored: unknown = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(stored) ? stored.filter((path) => typeof path === "string") : [];
  } catch {
    return [];
  }
}

export function remember(path: string): void {
  store([path, ...recent().filter((other) => other !== path)].slice(0, LENGTH));
}

export function forget(path: string): string[] {
  store(recent().filter((other) => other !== path));
  return recent();
}

function store(paths: string[]): void {
  localStorage.setItem(KEY, JSON.stringify(paths));
}
