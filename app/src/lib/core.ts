// Calls to the core. The types follow the Rust structures.
import { Channel, invoke as call } from "@tauri-apps/api/core";
import { note, noteError } from "./feedback";
import { described, isJournalOn, record } from "./journal";

/** Calls the core, and writes it in the journal unless the user refuses it. */
async function invoke<T>(name: string, values?: Record<string, unknown>): Promise<T> {
  const start = Date.now();
  // The end may never come.
  const step = note({ name, duration: null });
  if (isJournalOn()) record({ event: "start", name, values: described(values) });
  try {
    const result = await call<T>(name, values);
    const ms = Date.now() - start;
    if (isJournalOn()) record({ event: "end", name, ms, result: described(result) });
    step.duration = ms;
    return result;
  } catch (reason) {
    const ms = Date.now() - start;
    if (isJournalOn()) record({ event: "error", name, ms, reason: described(reason) });
    step.duration = ms;
    void noteError(step, reason);
    throw reason;
  }
}

export interface PageId {
  student: number;
  page: number;
  copy: number;
}

export interface Overview {
  name: string;
  /** Number of the subject, if it was kept after another one was made. */
  kept: string | null;
  directory: string;
  outdated: boolean;
  /** Annotated sheets that exist, and those that were sent by email. */
  annotated: number;
  sent: number;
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
  /** Whether somebody accepted what was read. */
  verified: boolean;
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
  /** Pages of the subjects that were kept, among those that were read. */
  kept: number;
  unrecognized: number;
  problems: string[];
}

/** What must be read again in a translated source. */
export interface Note {
  line: number;
  reason: "figure" | "lost" | "option" | "copied" | "random" | "changed" | "preamble" | "file";
  latex: string;
}

export interface Converted {
  name: string;
  notes: Note[];
  subject: Subject;
}

export interface Subject {
  source: string;
  typst: boolean;
  /** Names of the other files that could be the source. */
  others: string[];
  /** 0 if the source chooses it. */
  sheets: number;
  documents: { kind: string; exists: boolean }[];
  /** Whether the source changed since the subject was made. */
  outdated: boolean;
  /** Letters that are not printed, because the fonts do not have them. */
  missing_letters: string[];
  /** Subjects that were replaced, and can still be marked. */
  kept: { number: number; directory: string; first_sheet: number; last_sheet: number }[];
}

export interface Student {
  identifier: string;
  name: string;
}

export interface Association {
  student: number;
  copy: number;
  automatic: string | null;
  manual: string | null;
  name: string | null;
  shared: boolean;
}

export interface Students {
  list: string | null;
  key: string | null;
  code: string | null;
  several_sheets: boolean;
  codes: string[];
  columns: { name: string; duplicates: number }[];
  students: Student[];
  sheets: Association[];
  list_error: string | null;
}

export interface StudentChoices {
  list: string | null;
  key: string | null;
  code: string | null;
  severalSheets: boolean;
}

/** Why students chosen by hand prevent a change. */
export type AssociationConflict =
  | { conflict: "other_key"; stored: string; manual: number }
  | {
      conflict: "other_students";
      moved: { identifier: string; before: string | null; after: string | null }[];
    };

export type AssociationProblem =
  | { problem: "not_in_list"; student: number; copy: number; code: string }
  | { problem: "several_students"; student: number; copy: number; code: string; students: number }
  | { problem: "several_sheets"; code: string; sheets: number };

export interface AssociationReport {
  associated: number;
  problems: AssociationProblem[];
}

export interface Export {
  file: string;
  /** Number of characters that the encoding does not have. */
  replaced: number;
  topic_problems: string[];
  open: boolean;
}

export interface AnnotationProblem {
  student: number;
  copy: number;
  problem: string;
  page?: number;
  file?: string;
  reason?: string;
  text?: string;
}

export interface Annotated {
  sheets: { student: number; copy: number; file: string; state: string }[];
  problems: AnnotationProblem[];
  former_files: string[];
  topic_problems: string[];
}

export interface Prepared {
  subject: Subject;
  strategy_error: string | null;
}

/** Why a project cannot be created. */
export const creationErrors = ["there", "name", "large", "archive", "several", "source"] as const;

/** Error that a choice of the user may solve. */
export interface Failure {
  code:
    | "photocopies"
    | "commands"
    | "captured"
    | "previous"
    | "same"
    | "password"
    | "host"
    | "stopped"
    | "other_file"
    | "setting"
    | (typeof creationErrors)[number]
    | null;
  message: string;
}

export function failure(reason: unknown): Failure {
  if (typeof reason === "object" && reason && "message" in reason && "code" in reason) {
    return reason as Failure;
  }
  return { code: null, message: String(reason) };
}

const id = ({ student, page, copy }: PageId) => ({ student, page, copy });

export interface Model {
  id: string;
  language: string;
  title: string;
  description: string;
}

export const models = () => invoke<Model[]>("models");
export const projectsFolder = () => invoke<string | null>("projects_folder");
export const createProject = (
  folder: string,
  name: string,
  origin: { model: string | null; file: string | null },
) => invoke<string>("create_project", { folder, name, ...origin });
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
export const setVerified = (project: string, page: PageId, verified: boolean) =>
  invoke<void>("set_verified", { project, ...id(page), verified });
export const marks = (project: string) => invoke<Marks>("marks", { project });
export const updateStrategy = (project: string, renamed = false) =>
  invoke<Marks>("update_strategy", { project, renamed });
export const computeMarks = (project: string) => invoke<Marks>("compute_marks", { project });
export const importScans = (project: string, files: string[], photocopied: boolean | null) =>
  invoke<Imported>("import_scans", { project, files, photocopied });
export const subject = (project: string) => invoke<Subject>("subject", { project });
export function prepare(
  project: string,
  choices: { allowCommands: boolean; previous: "keep" | "replace" | null },
  line: (line: string) => void,
) {
  const log = new Channel<string>();
  log.onmessage = line;
  return invoke<Prepared>("prepare", { project, ...choices, log });
}
export function convertSource(
  project: string,
  allowCommands: boolean,
  line: (line: string) => void,
) {
  const log = new Channel<string>();
  log.onmessage = line;
  return invoke<Converted>("convert_source", { project, allowCommands, log });
}
export const useSource = (project: string, name: string) =>
  invoke<Subject>("use_source", { project, name });
/** Without an index, opens the source. */
export const openDocument = (project: string, document: number | null) =>
  invoke<void>("open_document", { project, document });

type Sheet = Pick<Association, "student" | "copy">;
const sheetId = ({ student, copy }: Sheet) => ({ student, copy });

export const students = (project: string) => invoke<Students>("students", { project });
/** `keep` tells what to do with the students chosen by hand, after a conflict. */
export const chooseStudents = (project: string, choices: StudentChoices, keep: boolean | null) =>
  invoke<Students | AssociationConflict>("choose_students", { project, ...choices, keep });
export const associate = (project: string) => invoke<AssociationReport>("associate", { project });
/** Without a student, the list does not have it or the automatic one is used. */
export const setAssociation = (
  project: string,
  sheet: Sheet,
  target: { identifier: string | null; unknown: boolean },
) => invoke<Students>("set_association", { project, ...sheetId(sheet), ...target });
export const nameImage = (project: string, sheet: Sheet) =>
  invoke<ArrayBuffer>("name_image", { project, ...sheetId(sheet) });

export const exportsAbsent = (project: string) => invoke<boolean>("exports_absent", { project });
export const exportMarks = (
  project: string,
  format: string,
  absent: boolean,
  language: string,
) => invoke<Export>("export", { project, format, absent, language });
/** Number of annotated sheets that are there. */
export const annotatedCount = (project: string) => call<number>("annotated_count", { project });
export const annotate = (project: string, language: string) =>
  invoke<Annotated>("annotate", { project, language });
export const openResult = (file: string) => invoke<void>("open_result", { file });
export const showResult = (file: string) => invoke<void>("show_result", { file });

/** Who sends the emails. The password is not here. */
export interface MailAccount {
  sendmail: boolean;
  host: string;
  /** The usual one if it is absent. */
  port: number | null;
  security: "none" | "tls" | "starttls";
  user: string;
  sender: string;
  cc: string;
  bcc: string;
  /** Seconds between two emails. */
  delay: number;
}

export interface MailText {
  /** The one with the most addresses if it is absent. */
  column: string | null;
  subject: string;
  text: string;
  html: boolean;
}

export interface MailDefaults {
  account: MailAccount | null;
  message: MailText;
  columns: string[];
}

export type Mail = { state: "ready" | "sent" | "failed"; reason?: string } & {
  student: number;
  copy: number;
  name: string;
  to: string;
  subject: string;
  text: string;
  file: string;
};

export interface NotSent {
  student: number;
  copy: number;
  reason: string;
  address?: string;
}

export interface Mails {
  sender: string;
  cc: string;
  bcc: string;
  column: string;
  attachments: string[];
  mails: Mail[];
  not_sent: NotSent[];
  stopped: string | null;
}

export const mailDefaults = (project: string, language: string) =>
  invoke<MailDefaults>("mail_defaults", { project, language });
/** Sends nothing. */
export const prepareMails = (
  project: string,
  language: string,
  choices: { account: MailAccount; message: MailText; again: boolean },
) => invoke<Mails>("prepare_mails", { project, language, ...choices });
/** Sends what was prepared last, with a delay in seconds between two emails. */
export function sendMails(
  project: string,
  work: string,
  password: string | null,
  delay: number,
  sent: (mail: Mail) => void,
) {
  const progress = new Channel<Mail>();
  progress.onmessage = sent;
  return invoke<Mails>("send_mails", { project, work, password, delay, progress });
}
export const sendTestMail = (
  project: string,
  work: string,
  password: string | null,
  index: number,
) => invoke<void>("send_test_mail", { project, work, password, index });
/** Whether AMC has the password of this server. */
export const hasAmcPassword = (project: string, account: MailAccount) =>
  invoke<boolean>("has_amc_password", { project, account });
/** Stops the printing or the sending with this name, after the current sheet. */
export const stop = (work: string) => invoke<void>("stop", { work });

/** Options of `options.xml`, under the names of AMC. */
export interface ProjectSettings {
  values: Record<string, string>;
  /** The boxes contain letters: students must fill them. */
  letters_in_boxes: boolean;
  /** The correct answers come from a sheet filled by the teacher. */
  postcorrect: boolean;
}

export const settings = (project: string, language: string) =>
  invoke<ProjectSettings>("settings", { project, language });
/** The error `setting` has the name of the wrong option as its message. */
export const saveSettings = (project: string, language: string, values: Record<string, string>) =>
  invoke<ProjectSettings>("save_settings", { project, language, values });

export interface PrintChoices {
  first_sheet: number;
  last_sheet: number;
  /** Absent if this system does not tell them. */
  printers: { name: string; default: boolean }[] | null;
  /** That of AMC. */
  preferred: string | null;
  preferred_sides: string | null;
  answer_sheet: AnswerSheet;
}

export type AnswerSheet = "standard" | "first" | "separate";

export interface Printed {
  sheets: { student: number; files: string[] }[];
  stopped: { student: number; reason: string } | null;
}

export type PrintTarget =
  | { folder: { path: string; replace: boolean } }
  | { printer: { name: string; sides: string } };

export const printChoices = (project: string) =>
  invoke<PrintChoices>("print_choices", { project });
/** Sheet and page of the subject of each page that would be printed. */
export const printPages = (
  project: string,
  first: number,
  last: number,
  answerSheet: AnswerSheet,
) => invoke<[sheet: number, page: number][]>("print_pages", { project, first, last, answerSheet });
export const printPage = (project: string, page: number) =>
  invoke<ArrayBuffer>("print_page", { project, page });
export function printSheets(
  project: string,
  work: string,
  language: string,
  choices: { target: PrintTarget; first: number; last: number; answerSheet: AnswerSheet },
  printed: () => void,
) {
  const progress = new Channel<unknown>();
  progress.onmessage = printed;
  return invoke<Printed>("print_sheets", { project, work, language, ...choices, progress });
}

export interface NewVersion {
  version: string;
  /** Otherwise the user must download it, or use a package manager. */
  can_install: boolean;
  must_move: boolean;
}

/** Asks GitHub whether there is a newer version. */
export const lookForUpdate = () => invoke<NewVersion | null>("look_for_update");
export function downloadUpdate(advance: (part: number) => void) {
  const progress = new Channel<number>();
  progress.onmessage = advance;
  return invoke<void>("download_update", { progress });
}
/** The application stops, and the new one starts. */
export const installUpdate = () => invoke<void>("install_update");
export const openRelease = () => invoke<void>("open_release");

// Visual editor. Its calls are not in the journal, except the first and the last
// ones: there are several ones each second.

export type Piece =
  | { kind: "text"; text: string; bold: boolean; italic: boolean }
  | { kind: "math"; code: string; display: boolean; bold: boolean; italic: boolean }
  | { kind: "code"; code: string; bold: boolean; italic: boolean }
  | { kind: "break" }
  | { kind: "paragraph" };
export type OptionValue = boolean | number | string | number[];
export interface Options {
  values: [name: string, value: OptionValue][];
  /** Names of those that are not a plain value. */
  others: string[];
}
export interface Answer {
  /** Null if the answer is some code. */
  good: boolean | null;
  body: Piece[];
  options: Options;
}
export type QuestionKind = "choice" | "open" | "number";
export interface Question {
  part: "question";
  kind: QuestionKind;
  name: string;
  group: string | null;
  body: Piece[];
  answers: Answer[];
  answers_inside: boolean;
  options: Options;
  target: string | null;
}
export type Part = { first_line: number; last_line: number; movable: boolean } & (
  | { part: "text"; body: Piece[] }
  | { part: "group"; name: string; shuffle: boolean; options: Options }
  | Question
);
export interface Outline {
  settings: Options | null;
  parts: Part[];
  groups: string[];
  problems: { line: number; message: string }[];
}
export interface Draft {
  source: string;
  outline: Outline;
  /** The part that has just changed. */
  part: number | null;
}
export type Change =
  | { change: "body"; part: number; body: Piece[] }
  | { change: "name"; part: number; name: string }
  | { change: "option"; part: number; name: string; value: OptionValue | null }
  | { change: "target"; part: number; target: string }
  | { change: "group"; part: number; group: string | null }
  | { change: "answer"; part: number; answer: number; body: Piece[] }
  | { change: "good"; part: number; answer: number; good: boolean }
  | { change: "answer_scoring"; part: number; answer: number; scoring: string | null }
  | { change: "add_answer"; part: number; good: boolean }
  | { change: "remove_answer"; part: number; answer: number }
  | { change: "move_answer"; part: number; answer: number; to: number }
  | { change: "add_question"; kind: QuestionKind; name: string; group: string | null }
  | { change: "add_text"; part: number | null; text: string }
  | { change: "duplicate"; part: number; name: string }
  | { change: "remove"; part: number }
  | { change: "move"; part: number; to: number }
  | { change: "setting"; name: string; value: OptionValue | null };
export interface Preview {
  /** SVG files. */
  pages: string[];
  /** Where the questions start. `top` is the part of the page that is above. */
  spots: { question: string; page: number; top: number }[];
  mistakes: { place: [file: string, line: number] | null; message: string }[];
}

export const openDraft = (project: string) => invoke<Draft>("open_draft", { project });
export const readDraft = (source: string) => call<Draft>("read_draft", { source });
export const changeDraft = (source: string, change: Change) =>
  call<Draft>("change_draft", { source, change });
export const previewDraft = (project: string, source: string, answers: boolean) =>
  call<Preview>("preview_draft", { project, source, answers });
export const saveDraft = (project: string, old: string, source: string) =>
  invoke<void>("save_draft", { project, old, new: source });
