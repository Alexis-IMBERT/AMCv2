// What the application remembers on this computer.
//
// The storage can be full, or closed by the system. A choice is then kept
// until the application stops, instead of an error in the middle of an action.
const unsaved = new Map<string, string>();

export function stored(key: string): string | null {
  const value = unsaved.get(key);
  if (value !== undefined) return value;
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

export function store(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
    unsaved.delete(key);
  } catch {
    unsaved.set(key, value);
  }
}
