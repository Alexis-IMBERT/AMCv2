import type { PageId, Point, Reading } from "./core";

export type Filter = "all" | "check" | "corrected" | "missing" | "verified" | "unverified";
export type Order = "sheet" | "doubt";

/** Line of the list of pages. */
export interface Entry extends PageId {
  /** A page is doubtful until somebody corrects it. */
  status: "corrected" | "doubtful" | "missing" | null;
  /** Whether somebody accepted the page. */
  verified: boolean;
  /** How close a box is to a threshold: 10 if it is on it, as in AMC. */
  sensitivity: number | null;
  /** How far the corner marks are from their places, as in AMC. */
  error: number | null;
  /** The worst of both, 1 at the limit above which a page is doubtful. */
  doubt: number;
}

/** Part of the limit, which may be 0. */
const part = (value: number | null, limit: number) =>
  value === null || value <= 0 ? 0 : limit > 0 ? value / limit : Infinity;

/** Pages that were read and pages that are missing. The order does not depend
 * on the corrections, so that a page does not move when it is corrected. */
export function entries(reading: Reading, order: Order = "sheet"): Entry[] {
  const read = reading.pages.map((page): Entry => {
    const { student, copy, sensitivity, error, verified } = page;
    const doubt = Math.max(
      part(sensitivity, reading.sensitivity_limit),
      part(error, reading.error_limit),
    );
    const status = page.corrected_at !== null ? "corrected" : doubt > 1 ? "doubtful" : null;
    return { student, page: page.page, copy, status, verified, sensitivity, error, doubt };
  });
  const missing = reading.missing.map((page): Entry => ({
    ...page,
    status: "missing",
    verified: false,
    sensitivity: null,
    error: null,
    doubt: 0,
  }));
  // Two infinite doubts have no difference.
  const byDoubt = (a: Entry, b: Entry) =>
    order === "sheet" || a.doubt === b.doubt ? 0 : b.doubt - a.doubt;
  return [...read, ...missing].sort(
    (a, b) => byDoubt(a, b) || a.student - b.student || a.copy - b.copy || a.page - b.page,
  );
}

export function matches(entry: Entry, filter: Filter): boolean {
  switch (filter) {
    case "all":
      return true;
    case "check":
      return entry.status === "doubtful" && !entry.verified;
    case "corrected":
      return entry.status === "corrected";
    case "missing":
      return entry.status === "missing";
    case "verified":
      return entry.verified;
    case "unverified":
      return !entry.verified && entry.status !== "missing";
  }
}

export const key = (page: PageId) => `${page.student}/${page.page}:${page.copy}`;

/** Number of a sheet, with that of the photocopy if there is one. */
export const sheetName = (page: { student: number; copy: number }) =>
  page.copy > 0 ? `${page.student}:${page.copy}` : `${page.student}`;

/** The same shape, larger around its center: what is under a box stays visible. */
export function enlarged(corners: readonly Point[], scale: number): Point[] {
  const center = (axis: 0 | 1) =>
    corners.reduce((sum, corner) => sum + corner[axis], 0) / corners.length;
  const [x, y] = [center(0), center(1)];
  return corners.map((corner) => [x + (corner[0] - x) * scale, y + (corner[1] - y) * scale]);
}
