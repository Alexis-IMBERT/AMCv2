// Options that the user can change, in the order of the window. Their names are
// those of AMC; the core knows their default values and checks them.

/** A value and the end of the name of its text, or the value alone to show it. */
type Choice = readonly [value: string, text?: string];

export interface Field {
  name: string;
  kind: "text" | "long" | "number" | "flag" | "color" | "choice";
  choices?: readonly Choice[];
  hint?: true;
}

const encodings: Choice[] = [
  ["UTF-8"],
  ["ISO-8859-1"],
  ["ISO-8859-15"],
  ["windows-1252"],
  ["macintosh"],
];
const shapes: Choice[] = [
  ["none", "none"],
  ["circle", "circle"],
  ["mark", "mark"],
  ["box", "box"],
];
const flows: Choice[] = [
  ["", "none"],
  ["h", "horizontal"],
  ["v", "vertical"],
];

const field = (kind: Field["kind"]) => (name: string, hint?: "hint") => ({
  name,
  kind,
  ...(hint && { hint: true as const }),
});
const text = field("text");
const long = field("long");
const number = field("number");
const flag = field("flag");
const color = field("color");
const choice = (name: string, choices: readonly Choice[], hint?: "hint"): Field => ({
  ...field("choice")(name, hint),
  choices,
});

export type GroupName =
  | "reading"
  | "marks"
  | "subject"
  | "scans"
  | "students"
  | "annotation"
  | "export";

export const groups: { name: GroupName; fields: Field[] }[] = [
  {
    name: "reading",
    fields: [number("seuil", "hint"), number("seuil_up", "hint")],
  },
  {
    name: "marks",
    fields: [
      number("note_max", "hint"),
      flag("note_max_plafond"),
      number("note_null"),
      number("note_min", "hint"),
      number("note_grain", "hint"),
      choice("note_arrondi", [
        ["inf", "down"],
        ["normal", "nearest"],
        ["sup", "up"],
      ]),
      number("postcorrect_student", "hint"),
      number("postcorrect_copy"),
      flag("postcorrect_set_multiple"),
    ],
  },
  {
    name: "subject",
    fields: [
      text("nom_examen"),
      text("code_examen"),
      number("nombre_copies", "hint"),
      choice("moteur_latex_b", [["pdflatex"], ["xelatex"], ["lualatex"]]),
    ],
  },
  { name: "students", fields: [choice("encodage_liste", encodings)] },
  {
    name: "scans",
    fields: [
      flag("try_three"),
      flag("ignore_red"),
      number("tolerance_marque_inf", "hint"),
      number("tolerance_marque_sup"),
      number("box_size_proportion"),
      number("bw_threshold", "hint"),
      number("vector_scan_density"),
    ],
  },
  {
    name: "annotation",
    fields: [
      choice("annote_position", [
        ["marges", "margins"],
        ["marge", "margin"],
        ["case", "boxes"],
        ["zones", "areas"],
        ["none", "nowhere"],
      ]),
      text("annote_ecart"),
      long("verdict", "hint"),
      text("verdict_q", "hint"),
      text("verdict_qc", "hint"),
      number("annote_chsign"),
      text("annote_font_name"),
      color("annote_color"),
      flag("annote_rtl"),
      choice("symbole_1_1_type", shapes),
      color("symbole_1_1_color"),
      choice("symbole_0_1_type", shapes),
      color("symbole_0_1_color"),
      choice("symbole_1_0_type", shapes),
      color("symbole_1_0_color"),
      choice("symbole_0_0_type", shapes),
      color("symbole_0_0_color"),
      number("symboles_trait"),
      flag("symboles_indicatives"),
      choice("regroupement_type", [
        ["STUDENTS", "each"],
        ["ALL", "all"],
      ]),
      text("modele_regroupement", "hint"),
      flag("ascii_filenames"),
      flag("regroupement_compose"),
      flag("add_corrected"),
      choice("embedded_format", [["jpeg", "jpeg"], ["png", "png"]]),
      number("embedded_jpeg_quality"),
      text("embedded_max_size", "hint"),
    ],
  },
  {
    name: "export",
    fields: [
      choice("export_sort", [
        ["n", "name"],
        ["i", "sheet"],
        ["l", "line"],
        ["m", "lowest"],
        ["r", "highest"],
      ]),
      flag("export_include_abs"),
      choice("delimiteur_decimal", [
        [",", "comma"],
        [".", "point"],
      ]),
      text("export_ods_columns", "hint"),
      choice("export_ods_stats", flows),
      choice("export_ods_statsindic", flows),
      choice("export_ods_group", [
        ["0", "none"],
        ["1", "sum"],
        ["2", "percentage"],
      ]),
      text("export_ods_groupsep", "hint"),
      flag("export_ods_filter"),
      text("export_csv_columns"),
      choice("export_csv_separateur", [
        [";", "semicolon"],
        [",", "comma"],
        ["TAB", "tab"],
      ]),
      choice("export_csv_ticked", [
        ["", "none"],
        ["01", "digits"],
        ["AB", "letters"],
      ]),
      choice("encodage_csv", encodings),
      number("export_ncols"),
      choice("export_pagesize", [["a4", "a4"], ["a3", "a3"], ["letter", "letter"], ["legal", "legal"]]),
    ],
  },
];

const shared: Record<string, string> = {
  symbole_0_0_type: "symbol",
  symbole_0_1_type: "symbol",
  symbole_1_0_type: "symbol",
  symbole_1_1_type: "symbol",
  export_ods_stats: "flow",
  export_ods_statsindic: "flow",
};

/** Name of the text of a choice. */
export const choiceText = (field: string, text: string) => `set-${shared[field] ?? field}-${text}`;

const value = (text: string | undefined) => Number((text ?? "").replace(",", ".") || NaN);

/**
 * Whether AMC removes this option from the project when it opens it: it only
 * has it in the preferences of the user.
 */
export const isForgotten = (name: string) =>
  /^(try_three|ignore_red|tolerance_|box_size|bw_|vector_|symbole|annote_(ecart|chsign|font|color)|ascii_|embedded_|delimiteur_)/.test(
    name,
  );

/** What is wrong with the darkness from which a box is ticked. */
export function thresholdProblem(
  values: Record<string, string>,
  lettersInBoxes: boolean,
): "letters" | "order" | null {
  const low = value(values["seuil"]);
  if (low >= value(values["seuil_up"])) return "order";
  return lettersInBoxes && low < 0.4 ? "letters" : null;
}

/** Whether the names of the annotated sheets tell whose they are. Without a
 * model, AMC uses the number of the sheet and the name of the student. */
export const namesStudents = (model: string) =>
  !model.trim() || /\((?!(n|version|versionsuffix)\))[^()]+\)/i.test(model);

/** What is stored when the marks are rounded or not, as AMC reads it. */
export const isRounded = (values: Record<string, string>) => value(values["note_grain"]) > 0;
