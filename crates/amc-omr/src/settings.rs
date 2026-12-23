use amc_project::Options;

use crate::{Error, Result};

/// How photocopied sheets of several pages are told apart: all copies have the
/// same numbers, so the order of the scans tells which pages go together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grouping {
    /// The pages of a copy follow each other. Nothing is read if a page is
    /// missing or not recognized.
    Strict,
    /// Same, but pages that are not recognized are left out.
    SkipUnrecognized,
    /// A new copy starts when the page number does not increase.
    Increasing,
    /// Each copy has its own file: its number starts the name of the scans.
    File,
}

/// How scans are read. The default values are those of AMC.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Accepted size of corner marks: relative difference below and above.
    pub mark_tolerance: (f64, f64),
    /// Part of a box that is measured, so as to leave out its border.
    pub box_proportion: f64,
    /// Brightness, relative to the lightest pixel, below which a pixel is dark.
    pub dark_threshold: f64,
    /// Whether red ink is considered as white.
    pub ignore_red: bool,
    /// Whether three corner marks are enough.
    pub three_marks: bool,
    /// Whether some sheets were photocopied. Without a value, it is deduced
    /// from the previous scans.
    pub photocopied: Option<bool>,
    pub grouping: Grouping,
    /// Number of the first photocopy, for sheets read from now on.
    pub first_copy: Option<i64>,
    /// Whether to save images of the pages with the boxes that were read.
    pub report_images: bool,
    /// Password of the PDF files to import, or an empty text.
    pub pdf_password: String,
    /// Pixels per inch of the images made from PDF pages, except those that are
    /// already images.
    pub pdf_density: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mark_tolerance: (0.2, 0.2),
            box_proportion: 0.8,
            dark_threshold: 0.6,
            ignore_red: false,
            three_marks: true,
            photocopied: None,
            grouping: Grouping::Strict,
            first_copy: None,
            report_images: false,
            pdf_password: String::new(),
            pdf_density: 250.0,
        }
    }
}

impl Settings {
    pub fn from_options(options: &Options) -> Result<Self> {
        let default = Self::default();
        let text = |name| options.text(name).map(str::trim).filter(|t| !t.is_empty());
        let proportion = |name: &'static str, default: f64| match text(name) {
            None => Ok(default),
            Some(value) => value
                .replace(',', ".")
                .parse()
                .ok()
                .filter(|number| (0.0..=1.0).contains(number))
                .ok_or_else(|| invalid(name, value)),
        };
        // Same truth as in Perl.
        let boolean = |name, default| {
            options
                .text(name)
                .map_or(default, |value| !matches!(value, "" | "0"))
        };
        Ok(Self {
            mark_tolerance: (
                proportion("tolerance_marque_inf", default.mark_tolerance.0)?,
                proportion("tolerance_marque_sup", default.mark_tolerance.1)?,
            ),
            box_proportion: proportion("box_size_proportion", default.box_proportion)?,
            dark_threshold: proportion("bw_threshold", default.dark_threshold)?,
            ignore_red: boolean("ignore_red", default.ignore_red),
            three_marks: boolean("try_three", default.three_marks),
            photocopied: match text("auto_capture_mode") {
                Some("0") => Some(false),
                Some("1") => Some(true),
                _ => None,
            },
            grouping: match text("multi_scan_mode") {
                None | Some("strict") => Grouping::Strict,
                Some("skip-unrecognized") => Grouping::SkipUnrecognized,
                Some("increasing") => Grouping::Increasing,
                Some("file") => Grouping::File,
                Some(value) => return Err(invalid("multi_scan_mode", value)),
            },
            first_copy: None,
            report_images: boolean("report_image", default.report_images),
            pdf_password: options.text("pdf_password").unwrap_or_default().into(),
            pdf_density: match text("vector_scan_density") {
                None => default.pdf_density,
                Some(value) => value
                    .parse()
                    .ok()
                    .filter(|density| (1.0..=1200.0).contains(density))
                    .ok_or_else(|| invalid("vector_scan_density", value))?,
            },
        })
    }
}

fn invalid(name: &'static str, value: &str) -> Error {
    Error::InvalidOption {
        name,
        value: value.into(),
    }
}
