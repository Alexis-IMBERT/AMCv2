// Calls to the core. The types follow the Rust structures.
import { invoke } from "@tauri-apps/api/core";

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
  names_error: string | null;
}

const id = ({ student, page, copy }: PageId) => ({ student, page, copy });

export const overview = (project: string) => invoke<Overview>("overview", { project });
export const upgrade = (project: string) => invoke("upgrade", { project });
export const readPages = (project: string) => invoke<Reading>("read_pages", { project });
export const pageBoxes = (project: string, page: PageId) =>
  invoke<PageBoxes>("page_boxes", { project, ...id(page) });
export const pageImage = (project: string, page: PageId) =>
  invoke<ArrayBuffer>("page_image", { project, ...id(page) });
export const setTicked = (project: string, page: PageId, ticked: [number, number][]) =>
  invoke<void>("set_ticked", { project, ...id(page), ticked });
export const undoTicked = (project: string, page: PageId) =>
  invoke<void>("undo_ticked", { project, ...id(page) });
export const marks = (project: string) => invoke<Marks>("marks", { project });
export const updateStrategy = (project: string) => invoke<Marks>("update_strategy", { project });
export const computeMarks = (project: string) => invoke<Marks>("compute_marks", { project });
