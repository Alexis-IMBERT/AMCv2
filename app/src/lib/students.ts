import type { Association, Student } from "./core";

/** Identifier that AMC gives to a sheet whose student is not in the list. */
const UNKNOWN = "NONE";

export type Status = "automatic" | "by-hand" | "unknown" | "shared" | "unlisted" | "none";

/** How the student of a sheet is known. */
export function status(sheet: Association, severalSheets: boolean): Status {
  if (sheet.manual === UNKNOWN) return "unknown";
  if (!(sheet.manual ?? sheet.automatic)) return "none";
  if (sheet.name === null) return "unlisted";
  if (sheet.shared && !severalSheets) return "shared";
  return sheet.manual === null ? "automatic" : "by-hand";
}

/** Whether somebody must still choose the student. */
export const toCheck = (status: Status) => ["none", "unlisted", "shared"].includes(status);

const simple = (text: string) =>
  text.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

/** Students whose name or identifier contains each of the words, whatever the
 * accents. */
export function search(students: Student[], text: string): Student[] {
  const words = simple(text).split(/\s+/);
  return students.filter((student) => {
    const target = simple(`${student.name} ${student.identifier}`);
    return words.every((word) => target.includes(word));
  });
}
