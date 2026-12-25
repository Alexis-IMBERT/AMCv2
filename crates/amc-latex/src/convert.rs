//! Translation of the source of a project to Typst.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use amc_convert::Outcome;
pub use amc_convert::{Note, Reason};
use amc_project::Project;
use serde::Serialize;

use crate::{Error, Result, Settings, prepare::Builder};

/// Runs that try to draw the figures: LaTeX may miss those that come after an error.
const DRAWINGS: usize = 4;
/// Name, without its extension, of the document that LaTeX makes with the figures.
const JOB: &str = "amcv2-figures";

/// What a translation has written.
#[derive(Debug, Clone, Serialize)]
pub struct Converted {
    pub source: PathBuf,
    /// The passages that LaTeX has drawn, one on each page.
    pub figures: Option<PathBuf>,
    /// What a person must read again.
    pub notes: Vec<Note>,
}

/// Writes the source of a project in Typst, next to the original one. Nothing else
/// changes in the project.
pub fn convert(
    project: &Project,
    settings: &Settings,
    log: &mut dyn FnMut(&str),
) -> Result<Converted> {
    if settings.is_typst() {
        return Err(Error::AlreadyTypst);
    }
    let source = typst_path(&settings.source);
    let figures = source.with_extension("figures.pdf");
    let name = figures.file_name().unwrap_or_default().to_string_lossy();
    let (typst, notes, document) = translate(project, settings, &name, log)?;
    fs::write(&source, typst).map_err(Error::write(&source))?;
    if let Some(document) = &document {
        fs::write(&figures, document).map_err(Error::write(&figures))?;
    }
    Ok(Converted {
        source,
        figures: document.map(|_| figures),
        notes,
    })
}

/// The source in Typst, the notes and the file of the figures, which `figures` names.
fn translate(
    project: &Project,
    settings: &Settings,
    figures: &str,
    log: &mut dyn FnMut(&str),
) -> Result<(String, Vec<Note>, Option<Vec<u8>>)> {
    let mut builder = Builder::new(project, settings, log)?;
    let path = builder.latex_source()?;
    let bytes = fs::read(&path).map_err(|source| Error::Read { path, source })?;
    let (encoding, source) = Encoding::decode(&bytes);
    let directory = builder.compiler.directory.clone();
    let load = |name: &str| {
        let bytes = fs::read(directory.join(name)).ok()?;
        Some(Encoding::decode(&bytes).1)
    };
    let mut conversion = amc_convert::convert(&source, &load);
    let mut document = None;
    if !conversion.figures.is_empty() {
        let mut outcomes = BTreeMap::new();
        // The document must be in the folder of the source, for the files it reads.
        let file = tempfile::Builder::new()
            .prefix(JOB)
            .suffix(".tex")
            .tempfile_in(&directory)
            .map_err(Error::write(&directory))?;
        let name = file.path().file_name().unwrap_or_default();
        builder.compiler.source = name.to_string_lossy().into_owned();
        builder.compiler.job = JOB.to_owned();
        let mut wanted: Vec<usize> = (0..conversion.figures.len()).collect();
        for _ in 0..DRAWINGS {
            let source = encoding.encode(&conversion.figures_source(&wanted));
            fs::write(file.path(), source).map_err(Error::write(file.path()))?;
            let output = match builder.compiler.draw() {
                Ok(output) => output,
                // Without LaTeX, or a package that the source needs, the marks in the
                // text tell what to do.
                Err(Error::NoOutput(_) | Error::Command { .. }) => break,
                Err(error) => return Err(error),
            };
            let log = fs::read(output.file("log")?).unwrap_or_default();
            outcomes = amc_convert::outcomes(&String::from_utf8_lossy(&log));
            document = output.file("pdf").ok().and_then(|path| fs::read(path).ok());
            // Without the figures that fail, the others may be right.
            let first = wanted
                .iter()
                .position(|i| outcomes.get(i).is_none_or(|o| *o == Outcome::Failed));
            let Some(first) = first else { break };
            let failed = |i: &usize| outcomes.get(i) == Some(&Outcome::Failed);
            let bad = wanted[first];
            wanted.retain(|i| *i != bad && !failed(i));
            if wanted.is_empty() {
                break;
            }
        }
        builder.compiler.clean()?;
        if document.is_none() {
            outcomes.clear();
        }
        let is_drawn = |outcome: &Outcome| matches!(outcome, Outcome::Drawn(_));
        if !outcomes.values().any(is_drawn) {
            document = None;
        }
        conversion.place_figures(figures, &outcomes);
    }
    Ok((conversion.typst, conversion.notes, document))
}

/// Place of a source in Typst made from this one: a file that does not exist yet,
/// and that is not the library.
fn typst_path(source: &Path) -> PathBuf {
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    let stem = if stem == "amc" { "sujet".into() } else { stem };
    (1..)
        .map(|i| match i {
            1 => source.with_file_name(format!("{stem}.typ")),
            i => source.with_file_name(format!("{stem}-{i}.typ")),
        })
        .find(|path| !path.exists())
        .unwrap_or_default()
}

/// How the bytes of an old source make letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Utf8,
    /// Latin-1, with the letters that Windows adds to it.
    Latin1,
}

/// Letters of Windows for the bytes 0x80 to 0x9f.
const WINDOWS: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";

impl Encoding {
    fn decode(bytes: &[u8]) -> (Self, String) {
        if let Ok(text) = std::str::from_utf8(bytes) {
            return (Self::Utf8, text.to_owned());
        }
        let windows: Vec<char> = WINDOWS.chars().collect();
        let letter = |&byte: &u8| match byte {
            0x80..=0x9f => windows[usize::from(byte - 0x80)],
            _ => char::from(byte),
        };
        (Self::Latin1, bytes.iter().map(letter).collect())
    }

    fn encode(self, text: &str) -> Vec<u8> {
        if self == Self::Utf8 {
            return text.as_bytes().to_vec();
        }
        let byte = |c: char| {
            let place = WINDOWS.chars().position(|w| w == c);
            place.map_or(u8::try_from(c).unwrap_or(b'?'), |i| 0x80 + i as u8)
        };
        text.chars().map(byte).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_encodings() {
        let bytes = b"\xe9t\xe9 \x9cuvre \x80";
        let (encoding, text) = Encoding::decode(bytes);
        assert_eq!(text, "été œuvre €");
        assert_eq!(encoding.encode(&text), bytes);
        assert_eq!(
            Encoding::decode("été".as_bytes()),
            (Encoding::Utf8, "été".into())
        );
    }

    #[test]
    fn a_new_source_replaces_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("exam.tex");
        assert_eq!(typst_path(&source), folder.path().join("exam.typ"));
        fs::write(folder.path().join("exam.typ"), "").unwrap();
        assert_eq!(typst_path(&source), folder.path().join("exam-2.typ"));
        assert_eq!(
            typst_path(&folder.path().join("amc.tex")),
            folder.path().join("sujet.typ")
        );
    }
}
