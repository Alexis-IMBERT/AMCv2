//! Options of the project that the window can change. They stay in
//! `options.xml`, under the names of AMC.

use std::{collections::BTreeMap, path::PathBuf};

use amc_project::{Options, Project};
use amc_report::{Annotation, Color, Language};
use serde::Serialize;

use crate::{
    commands::{Failure, Result, open, text},
    results,
};

/// Which values an option can have. The core checks the texts itself.
#[derive(Clone, Copy)]
enum Kind {
    Text,
    Flag,
    Color,
    Number,
    /// A number, or nothing.
    Limit,
    /// From 0 to 1.
    Proportion,
    /// A number with its unit. The core checks it.
    Length,
    /// A whole number that is not negative.
    Count,
}

use Kind::{Count, Flag, Length, Limit, Number, Proportion, Text};

/// Each option with its value when neither the project nor the preferences of
/// the user have one.
const SETTINGS: [(&str, Kind, &str); 65] = [
    ("nom_examen", Text, ""),
    ("code_examen", Text, ""),
    ("nombre_copies", Count, "0"),
    ("moteur_latex_b", Text, "pdflatex"),
    ("encodage_liste", Text, "UTF-8"),
    ("seuil", Proportion, "0.15"),
    ("seuil_up", Proportion, "1"),
    ("ignore_red", Flag, "0"),
    ("try_three", Flag, "1"),
    ("tolerance_marque_inf", Proportion, "0.2"),
    ("tolerance_marque_sup", Proportion, "0.2"),
    ("box_size_proportion", Proportion, "0.8"),
    ("bw_threshold", Proportion, "0.6"),
    ("vector_scan_density", Count, "250"),
    ("note_max", Number, "20"),
    ("note_max_plafond", Flag, "1"),
    ("note_null", Number, "0"),
    ("note_min", Limit, ""),
    ("note_grain", Number, "0.5"),
    ("note_arrondi", Text, "inf"),
    ("postcorrect_student", Count, "0"),
    ("postcorrect_copy", Count, "0"),
    ("postcorrect_set_multiple", Flag, "0"),
    ("annote_position", Text, "marges"),
    ("annote_ecart", Length, "1cm"),
    ("annote_rtl", Flag, "0"),
    ("verdict", Text, ""),
    ("verdict_q", Text, "\"%s/%m\""),
    ("verdict_qc", Text, "\"X\""),
    ("annote_chsign", Count, "4"),
    ("annote_font_name", Text, "Linux Libertine O 12"),
    ("annote_color", Kind::Color, "#ff0000"),
    ("symbole_0_0_type", Text, "none"),
    ("symbole_0_0_color", Kind::Color, "#000000"),
    ("symbole_0_1_type", Text, "circle"),
    ("symbole_0_1_color", Kind::Color, "#ff0000"),
    ("symbole_1_0_type", Text, "mark"),
    ("symbole_1_0_color", Kind::Color, "#ff0000"),
    ("symbole_1_1_type", Text, "mark"),
    ("symbole_1_1_color", Kind::Color, "#0000ff"),
    ("symboles_trait", Number, "2"),
    ("symboles_indicatives", Flag, "0"),
    ("regroupement_type", Text, "STUDENTS"),
    ("modele_regroupement", Text, "(N)-(ID)"),
    ("ascii_filenames", Flag, "1"),
    ("regroupement_compose", Flag, "0"),
    ("add_corrected", Flag, "0"),
    ("embedded_format", Text, "jpeg"),
    ("embedded_jpeg_quality", Count, "75"),
    ("embedded_max_size", Text, "1000x1500"),
    ("export_sort", Text, "n"),
    ("export_include_abs", Flag, "0"),
    ("delimiteur_decimal", Text, ","),
    (
        "export_ods_columns",
        Text,
        "student.copy,student.key,student.name",
    ),
    ("export_ods_stats", Text, ""),
    ("export_ods_statsindic", Text, ""),
    ("export_ods_group", Text, "0"),
    ("export_ods_groupsep", Text, ":"),
    ("export_ods_filter", Flag, "0"),
    (
        "export_csv_columns",
        Text,
        "student.copy,student.key,student.name",
    ),
    ("export_csv_separateur", Text, ";"),
    ("export_csv_ticked", Text, ""),
    ("encodage_csv", Text, "UTF-8"),
    ("export_ncols", Count, "2"),
    ("export_pagesize", Text, "a4"),
];

/// Options whose empty text is a choice, or an error for the first two. For the
/// others, it stands for the default value.
const EMPTY: [&str; 8] = [
    "seuil",
    "seuil_up",
    "note_arrondi",
    "verdict",
    "verdict_q",
    "verdict_qc",
    "export_ods_columns",
    "export_csv_columns",
];

type Values = BTreeMap<String, String>;

#[derive(Serialize)]
pub struct ProjectSettings {
    values: Values,
    #[serde(flatten)]
    style: amc_latex::Style,
}

/// Options in use, those of the preferences of the user included.
#[tauri::command(async)]
pub fn settings(project: PathBuf, language: &str) -> Result<ProjectSettings> {
    stored(&open(&project)?, language)
}

/// Stores the options that the user changed, or none if one is wrong: its name
/// is then the message of the error.
#[tauri::command(async)]
pub fn save_settings(
    project: PathBuf,
    values: Values,
    language: &str,
) -> std::result::Result<ProjectSettings, Failure> {
    let mut project = open(&project)?;
    let values = checked(&project, &values).map_err(|name| Failure::new("setting", name))?;
    let values: Vec<_> = values.iter().map(|(n, v)| (&**n, &**v)).collect();
    project.set_options(&values).map_err(text)?;
    Ok(stored(&project, language)?)
}

fn stored(project: &Project, language: &str) -> Result<ProjectSettings> {
    let options = project.options();
    let separator = options.text("export_ods_groupsep");
    let has_separator = separator.is_some_and(|text| !text.is_empty());
    let value = |(name, kind, default)| {
        let value = match options.text(name) {
            Some("") => match (name, kind) {
                ("note_max" | "note_grain", _) => "0",
                ("ascii_filenames", _) => default,
                (_, Flag) => "0",
                _ if EMPTY.contains(&name) => "",
                _ => default,
            },
            // AMC writes this one after some preparations.
            Some("cases") if name == "annote_position" => default,
            Some(value) => value,
            // Older projects only have the separator.
            None if name == "export_ods_group" && has_separator => "1",
            None => default,
        };
        // A wrong value is shown as it is.
        let written = written(kind, value).unwrap_or_else(|| value.to_owned());
        (name.to_owned(), written)
    };
    let mut values: Values = SETTINGS.into_iter().map(value).collect();
    if options.text("verdict").is_none() {
        let bare = project.with_options(Options::default());
        let annotation = Annotation::from_project(&bare, results::language(language));
        values.insert("verdict".into(), annotation.map_err(text)?.verdict);
    }
    Ok(ProjectSettings {
        values,
        style: amc_latex::style(project).map_err(text)?,
    })
}

/// The values as AMC writes them, or the name of one that is wrong. The other
/// options of the project are not checked: they may be wrong already.
fn checked<'a>(project: &Project, values: &'a Values) -> std::result::Result<Values, &'a str> {
    let mut checked = Values::new();
    for (name, value) in values {
        let setting = SETTINGS.iter().find(|(known, ..)| known == name);
        let value = setting.and_then(|(_, kind, _)| written(*kind, value));
        let value = value.ok_or(&**name)?;
        let options = Options::edit("<project/>", &[(name, &value)])
            .and_then(|xml| Options::parse(&xml))
            .map_err(|_| &**name)?;
        if options.own_text(name) != Some(&value) || !is_accepted(&project.with_options(options)) {
            return Err(name);
        }
        checked.insert(name.clone(), value);
    }
    Ok(checked)
}

/// Whether the core can use the options of the project.
fn is_accepted(project: &Project) -> bool {
    let options = project.options();
    amc_scoring::Settings::from_options(options).is_ok()
        && amc_omr::Settings::from_options(options).is_ok()
        && amc_report::Settings::from_project(project).is_ok()
        && Annotation::from_project(project, Language::English).is_ok()
}

/// The value as AMC writes it, if it is correct.
fn written(kind: Kind, value: &str) -> Option<String> {
    let number = || {
        let number = value.trim().replace(',', ".");
        let is_finite = number.parse::<f64>().is_ok_and(f64::is_finite);
        is_finite.then_some(number)
    };
    match kind {
        Text => Some(value.to_owned()),
        Length => Some(value.trim().replace(',', ".")),
        // Same truth as in Perl.
        Flag => Some(if matches!(value, "" | "0") { "0" } else { "1" }.into()),
        Kind::Color => Color::parse(value.trim()).map(|color| color.to_string()),
        Limit if value.trim().is_empty() => Some(String::new()),
        Number | Limit => number(),
        Proportion => number().filter(|number| {
            let number = number.parse();
            number.is_ok_and(|number: f64| (0.0..=1.0).contains(&number))
        }),
        Count => {
            let number = value.trim().parse::<u32>().ok()?;
            Some(number.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(options: &str) -> (tempfile::TempDir, Project) {
        let directory = tempfile::tempdir().unwrap();
        let options = format!("<project>{options}</project>");
        std::fs::write(directory.path().join("options.xml"), options).unwrap();
        let project = Project::open(directory.path()).unwrap();
        (directory, project)
    }

    fn values(values: &[(&str, &str)]) -> Values {
        let values = values.iter().map(|(n, v)| ((*n).into(), (*v).into()));
        values.collect()
    }

    /// What the core understands.
    fn meaning(project: &Project) -> String {
        let options = project.options();
        format!(
            "{:?}\n{:?}\n{:?}\n{:?}\n{:?}",
            amc_scoring::Settings::from_options(options).unwrap(),
            amc_omr::Settings::from_options(options).unwrap(),
            amc_report::Settings::from_project(project).unwrap(),
            amc_association::Settings::from_project(project),
            Annotation::from_project(project, Language::French).unwrap(),
        )
    }

    #[test]
    fn shows_the_values_in_use() {
        let old = "<seuil>0,3</seuil><annote_color>red</annote_color><note_max_plafond/>\
                   <export_ods_groupsep>.</export_ods_groupsep><verdict/>";
        let empty = SETTINGS
            .iter()
            .filter(|(name, ..)| !name.starts_with("seuil"));
        let empty: String = empty.map(|(name, ..)| format!("<{name}/>")).collect();
        for options in ["", old, &empty] {
            let (_directory, mut project) = project(options);
            let before = meaning(&project);
            let shown = stored(&project, "fr").unwrap().values;
            let written = checked(&project, &shown).unwrap();
            assert_eq!(written, shown);
            let all: Vec<_> = written.iter().map(|(n, v)| (&**n, &**v)).collect();
            project.set_options(&all).unwrap();
            assert_eq!(meaning(&project), before);
            assert_eq!(stored(&project, "en").unwrap().values, shown);
        }
    }

    #[test]
    fn has_a_place_for_each_option() {
        let window = include_str!("../../src/lib/settings.ts");
        for (name, ..) in SETTINGS {
            assert!(window.contains(&format!("\"{name}\"")), "{name}");
        }
    }

    #[test]
    fn stores_only_what_changed() {
        let (directory, _) = project("<a>1</a><note_max>20</note_max><seuil>?</seuil>");
        let path = directory.path().to_owned();
        let changed = values(&[
            ("note_max", "10,5"),
            ("annote_ecart", "1,5 cm"),
            ("verdict", "%(ID)\n%s"),
        ]);
        let after = save_settings(path.clone(), changed, "en").ok().unwrap();
        assert_eq!(after.values["note_max"], "10.5");
        let content = std::fs::read_to_string(path.join("options.xml")).unwrap();
        assert_eq!(
            content,
            "<project><a>1</a><note_max>10.5</note_max><seuil>?</seuil>  \
             <annote_ecart>1.5 cm</annote_ecart>\n  <verdict>%(ID)\n%s</verdict>\n</project>"
        );
    }

    #[test]
    fn refuses_wrong_values() {
        let (_directory, project) = project("");
        for (name, value) in [
            ("seuil", "15"),
            ("seuil", ""),
            ("note_max", "NaN"),
            ("note_grain", ""),
            ("nombre_copies", "-1"),
            ("annote_color", "reddish"),
            ("annote_ecart", "one cm"),
            ("annote_font_name", "Serif 0"),
            ("embedded_max_size", "big"),
            ("vector_scan_density", "0"),
            ("export_sort", "x"),
            ("nom_examen", "\u{1}"),
            ("texsrc", "/etc/passwd"),
        ] {
            let values = values(&[("seuil_up", "0.9"), (name, value)]);
            assert_eq!(checked(&project, &values), Err(name), "{value}");
        }
    }
}
