//! Printers of Windows.
//!
//! Windows has no command that prints a PDF file, and the programs that open
//! them often change the scale, which the corner marks do not allow. The pages
//! are drawn here, then printed at their real size by PowerShell, which every
//! Windows has.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use serde::Serialize;

use super::printer::{Printer, PrinterOption, output};
use crate::{Error, Result};

const SCRIPT: &str = include_str!("windows.ps1");
const PROGRAM: &str = "powershell.exe";
/// Pixels per inch.
const DENSITY: f64 = 400.0;
/// Option with the path of the file to write, for the printers that make some.
pub const OUTPUT_FILE: &str = "output-file";
/// Values of the option `sides` of CUPS, with those of Windows.
const SIDES: [(&str, &str); 3] = [
    ("one-sided", "Simplex"),
    ("two-sided-long-edge", "Vertical"),
    ("two-sided-short-edge", "Horizontal"),
];

/// What the script reads.
#[derive(Debug, Serialize)]
struct Job<'a> {
    printer: Option<&'a str>,
    title: &'a str,
    duplex: Option<&'static str>,
    /// File that receives what the printer would.
    file: Option<&'a str>,
    pages: Vec<PageImage>,
}

#[derive(Debug, Serialize)]
struct PageImage {
    image: PathBuf,
    /// In hundredths of an inch.
    width: f64,
    height: f64,
}

pub fn printers() -> Result<Vec<Printer>> {
    Ok(list(&output(&mut powershell())?))
}

/// Reads a name on each line. That of the system begins with a star.
fn list(text: &str) -> Vec<Printer> {
    let printer = |line: &str| {
        let default = line.starts_with('*');
        let name = line
            .strip_prefix(['*', ' '])
            .filter(|name| !name.is_empty())?;
        Some(Printer {
            name: name.to_owned(),
            default,
            options: vec![PrinterOption {
                name: "sides".into(),
                description: "2-Sided Printing".into(),
                values: SIDES.iter().map(|(name, _)| (*name).into()).collect(),
                default: None,
            }],
        })
    };
    text.lines().filter_map(printer).collect()
}

/// Prints a PDF file. The options are `sides` and [`OUTPUT_FILE`].
pub fn print(
    printer: Option<&str>,
    options: &[(String, String)],
    title: &str,
    file: &Path,
) -> Result<()> {
    let failed = |reason: String| Error::Print {
        program: PROGRAM.into(),
        reason,
    };
    let folder = tempfile::tempdir().map_err(|error| failed(error.to_string()))?;
    let mut job = Job {
        printer,
        title,
        duplex: None,
        file: None,
        pages: Vec::new(),
    };
    for (name, value) in options {
        let sides = SIDES.iter().find(|(side, _)| side == value);
        match (name.as_str(), sides) {
            ("sides", Some((_, duplex))) => job.duplex = Some(duplex),
            (OUTPUT_FILE, _) => job.file = Some(value),
            _ => return Err(failed(format!("unknown option {name}={value}"))),
        }
    }
    let sizes = amc_omr::pdf_page_sizes(file).map_err(failed)?;
    for (number, (width, height)) in (1..).zip(sizes) {
        let image = folder.path().join(format!("{number}.png"));
        let page = amc_omr::draw_pdf_page(file, number, DENSITY).map_err(failed)?;
        page.save(&image)
            .map_err(|error| failed(error.to_string()))?;
        job.pages.push(PageImage {
            image,
            width: width / 0.72,
            height: height / 0.72,
        });
    }
    let path = folder.path().join("job.json");
    let content = serde_json::to_vec(&job).map_err(|error| failed(error.to_string()))?;
    std::fs::write(&path, content).map_err(|error| failed(error.to_string()))?;
    output(powershell().env("AMCV2_PRINT_JOB", path)).map(drop)
}

fn powershell() -> Command {
    let mut command = amc_project::command(PROGRAM);
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .env_remove("AMCV2_PRINT_JOB");
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_names_of_the_printers() {
        let printers = list(" Microsoft Print to PDF\r\n*Étage 2\r\n\r\n");
        let names: Vec<_> = printers.iter().map(|p| (&*p.name, p.default)).collect();
        assert_eq!(
            names,
            [("Microsoft Print to PDF", false), ("Étage 2", true)]
        );
    }
}
