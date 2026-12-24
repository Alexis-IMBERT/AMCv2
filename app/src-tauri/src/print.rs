//! Printing of the subject.

use std::{ops::ControlFlow, path::PathBuf};

use amc_report::{
    AnswerSheet, Destination, Error, Printed, PrintedSheet, Printer, Printing, preferred_printer,
    printed_pages, printers,
};
use serde::{Deserialize, Serialize};
use tauri::{
    State,
    ipc::{Channel, Response},
};

use crate::{
    commands::{Failure, Result, jpeg, open, text},
    results::settings,
    stopping::Stopping,
};

/// Pixels per inch.
const PREVIEW_DENSITY: f64 = 110.0;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    Standard,
    First,
    Separate,
}

#[derive(Serialize)]
pub struct PrintChoices {
    first_sheet: i64,
    last_sheet: i64,
    /// None if this system does not tell them.
    printers: Option<Vec<Printer>>,
    /// That of AMC.
    preferred: Option<String>,
    /// Its value for the option `sides`.
    preferred_sides: Option<String>,
    answer_sheet: Order,
}

/// Where to print: in the files of a folder, or with a printer.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    Folder { path: PathBuf, replace: bool },
    Printer { name: String, sides: String },
}

#[tauri::command(async)]
pub fn print_choices(project: PathBuf) -> Result<PrintChoices> {
    let project = open(&project)?;
    let (first_sheet, last_sheet) = amc_latex::sheet_numbers(&project).map_err(text)?;
    let folder = Destination::Folder {
        path: PathBuf::new(),
        replace: false,
    };
    let printing = Printing::from_project(&project, folder, amc_report::Language::English);
    let preferred = preferred_printer(&project);
    let sides = preferred.iter().flat_map(|(_, options)| options);
    let sides = sides.filter(|(name, _)| name == "sides");
    Ok(PrintChoices {
        first_sheet,
        last_sheet,
        printers: printers().ok(),
        preferred_sides: sides.map(|(_, value)| value.clone()).next(),
        preferred: preferred.map(|(name, _)| name),
        answer_sheet: match printing.answer_sheet {
            AnswerSheet::Standard => Order::Standard,
            AnswerSheet::First => Order::First,
            AnswerSheet::Separate => Order::Separate,
        },
    })
}

impl From<Order> for AnswerSheet {
    fn from(order: Order) -> Self {
        match order {
            Order::Standard => Self::Standard,
            Order::First => Self::First,
            Order::Separate => Self::Separate,
        }
    }
}

/// Sheets from `first` to `last`, for a folder that is not known yet.
fn preview(project: &amc_project::Project, first: i64, last: i64, order: Order) -> Printing {
    let folder = Destination::Folder {
        path: PathBuf::new(),
        replace: false,
    };
    Printing {
        sheets: Some((first..=last).collect()),
        answer_sheet: order.into(),
        ..Printing::from_project(project, folder, amc_report::Language::English)
    }
}

/// Sheet and page of the subject of each page that would be printed, in order.
#[tauri::command(async)]
pub fn print_pages(
    project: PathBuf,
    first: i64,
    last: i64,
    answer_sheet: Order,
) -> Result<Vec<(i64, usize)>> {
    let project = open(&project)?;
    printed_pages(&project, &preview(&project, first, last, answer_sheet)).map_err(text)
}

/// Page of the subject, as a JPEG file.
#[tauri::command(async)]
pub fn print_page(project: PathBuf, page: usize) -> Result<Response> {
    let project = open(&project)?;
    let subject = preview(&project, 0, 0, Order::Standard).subject;
    let image = amc_omr::draw_pdf_page(&subject, page, PREVIEW_DENSITY)?;
    jpeg(&image).map(Response::new)
}

/// Prints the sheets from `first` to `last`. `progress` receives each of them.
#[expect(clippy::too_many_arguments, reason = "these are choices of the user")]
#[tauri::command(async)]
pub fn print_sheets(
    project: PathBuf,
    work: &str,
    language: &str,
    target: Target,
    first: i64,
    last: i64,
    answer_sheet: Order,
    progress: Channel<PrintedSheet>,
    stopping: State<Stopping>,
) -> std::result::Result<Printed, Failure> {
    let project = open(&project)?;
    let language = settings(&project, language)?.language;
    let destination = match target {
        Target::Folder { path, replace } => Destination::Folder { path, replace },
        Target::Printer { name, sides } => {
            // The options that AMC has are for its own printer.
            let preferred = preferred_printer(&project).filter(|(other, _)| *other == name);
            let mut options = preferred.map_or_else(Vec::new, |(_, options)| options);
            options.retain(|(name, _)| name != "sides");
            options.push(("sides".into(), sides));
            Destination::Printer {
                name: Some(name),
                options,
            }
        }
    };
    let printing = Printing {
        sheets: Some((first..=last).collect()),
        answer_sheet: answer_sheet.into(),
        ..Printing::from_project(&project, destination, language)
    };
    let printed = amc_report::print(&project, &printing, |sheet| {
        // The sheets are printed even if the window cannot show them.
        let _ = progress.send(sheet.clone());
        if stopping.is_asked(work) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    printed.map_err(|error| match error {
        Error::OtherFile(_) => Failure::new("other_file", error),
        error => text(error).into(),
    })
}
