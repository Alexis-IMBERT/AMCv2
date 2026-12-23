import type { PageId, Reading } from "./core";

export type Filter = "all" | "check" | "corrected" | "missing";

/** Line of the list of pages. */
export interface Entry extends PageId {
  /** A page is doubtful until somebody corrects it. */
  status: "corrected" | "doubtful" | "missing" | null;
}

/** Pages that were read and pages that are missing, by sheet. */
export function entries(reading: Reading): Entry[] {
  const read = reading.pages.map((page): Entry => {
    const doubtful =
      (page.sensitivity ?? 0) > reading.sensitivity_limit ||
      (page.error ?? 0) > reading.error_limit;
    const { student, copy } = page;
    const status = page.corrected_at !== null ? "corrected" : doubtful ? "doubtful" : null;
    return { student, page: page.page, copy, status };
  });
  const missing = reading.missing.map((page): Entry => ({ ...page, status: "missing" }));
  return [...read, ...missing].sort(
    (a, b) => a.student - b.student || a.copy - b.copy || a.page - b.page,
  );
}

export function matches(entry: Entry, filter: Filter): boolean {
  switch (filter) {
    case "all":
      return true;
    case "check":
      return entry.status === "doubtful";
    case "corrected":
      return entry.status === "corrected";
    case "missing":
      return entry.status === "missing";
  }
}

export const key = (page: PageId) => `${page.student}/${page.page}:${page.copy}`;

/** Number of a sheet, with that of the photocopy if there is one. */
export const sheetName = (page: { student: number; copy: number }) =>
  page.copy > 0 ? `${page.student}:${page.copy}` : `${page.student}`;
