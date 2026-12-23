// Calls to the core. The types follow the Rust structures.
import { Channel, invoke } from "@tauri-apps/api/core";

export interface PageId {
  student: number;
  page: number;
  copy: number;
}

export interface Overview {
  name: string;
  directory: string;
  outdated: boolean;
  summary: {
    sheets: number;
    pages: number;
    questions: number;
    captured_pages: number;
    failed_scans: number;
    marks: number;
    associated: number;
  };
}

export interface ReadPage extends PageId {
  scan: string | null;
  scanned_at: number | null;
  corrected_at: number | null;
  error: number | null;
  sensitivity: number | null;
  overwritten: number;
}

export interface Reading {
  pages: ReadPage[];
  missing: PageId[];
  unrecognized: string[];
  sensitivity_limit: number;
  error_limit: number;
}

export type Point = [number, number];

export interface ReadBox {
  question: number;
  answer: number;
  name: string | null;
  darkness: number | null;
  by_hand: boolean | null;
  ticked: boolean;
  corners: [Point, Point, Point, Point];
}

export interface PageBoxes {
  scan: string | null;
  width: number;
  height: number;
  boxes: ReadBox[];
}

export interface Mark {
  student: number;
  copy: number;
  name: string | null;
  total: number;
  maximum: number;
  mark: number;
}

export interface Marks {
  marks: Mark[];
  outdated: boolean;
  check_error: string | null;
  names_error: string | null;
}

export interface Imported {
  read: number;
  replaced: number;
  unrecognized: number;
  problems: string[];
}

export interface Subject {
  source: string;
  /** 0 if the source chooses it. */
  sheets: number;
  documents: { kind: string; exists: boolean }[];
}

export interface Prepared {
  subject: Subject;
  strategy_error: string | null;
}

/** Error that a choice of the user may solve. */
export interface Failure {
  code: "photocopies" | "commands" | "captured" | null;
  message: string;
}

export function failure(reason: unknown): Failure {
  if (typeof reason === "object" && reason && "message" in reason && "code" in reason) {
    return reason as Failure;
  }
  return { code: null, message: String(reason) };
}

const id = ({ student, page, copy }: PageId) => ({ student, page, copy });

export const overview = (project: string) => invoke<Overview>("overview", { project });
export const upgrade = (project: string) => invoke("upgrade", { project });
export const readPages = (project: string) => invoke<Reading>("read_pages", { project });
export const pageBoxes = (project: string, page: PageId) =>
  invoke<PageBoxes>("page_boxes", { project, ...id(page) });
export const pageImage = (project: string, page: PageId) =>
  invoke<ArrayBuffer>("page_image", { project, ...id(page) });
export const setBox = (project: string, page: PageId, box: ReadBox, ticked: boolean) => {
  const { question, answer } = box;
  return invoke<void>("set_box", { project, ...id(page), question, answer, ticked });
};
export const undoTicked = (project: string, page: PageId) =>
  invoke<void>("undo_ticked", { project, ...id(page) });
export const marks = (project: string) => invoke<Marks>("marks", { project });
export const updateStrategy = (project: string) => invoke<Marks>("update_strategy", { project });
export const computeMarks = (project: string) => invoke<Marks>("compute_marks", { project });
export const importScans = (project: string, files: string[], photocopied: boolean | null) =>
  invoke<Imported>("import_scans", { project, files, photocopied });
export const subject = (project: string) => invoke<Subject>("subject", { project });
export function prepare(
  project: string,
  choices: { allowCommands: boolean; eraseCaptures: boolean },
  line: (line: string) => void,
) {
  const log = new Channel<string>();
  log.onmessage = line;
  return invoke<Prepared>("prepare", { project, ...choices, log });
}
/** Without an index, opens the source. */
export const openDocument = (project: string, document: number | null) =>
  invoke<void>("open_document", { project, document });
