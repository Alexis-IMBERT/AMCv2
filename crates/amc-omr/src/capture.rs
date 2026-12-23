use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use amc_project::Project;
use rayon::prelude::*;
use serde::Serialize;

use crate::{
    Error, Grouping, GroupingError, Page, Problem, Result, Settings, grouping,
    import::unique,
    layout::Layout,
    read::{identify, read},
    store::Store,
};

/// What became of a scan.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Reading {
    pub scan: PathBuf,
    /// Number of the subject of this page, if it is not the current one but one
    /// that was kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept_subject: Option<u32>,
    #[serde(flatten)]
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Read(Read),
    /// The scan is listed in the project as not recognized.
    Failed(Problem),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Read {
    #[serde(flatten)]
    pub page: Page,
    /// Number of the photocopy, or 0.
    pub copy: i64,
    /// Whether this page had already been read. The new scan replaces it.
    pub replaced: bool,
    /// Whether the scan was upside down. Its file was turned.
    pub upside_down: bool,
    /// Distance between the marks and their expected position, in pixels. It is
    /// 0 if only three marks were found, as they are always placed exactly.
    pub error: f64,
}

/// Reads scans and stores the darkness of the boxes in the project.
///
/// Each file must hold one page, as a bitmap image. Files that are upside down
/// are replaced by the same image in the right direction, as AMC does: do not
/// give files that must not change. A file given several times is read once.
pub fn capture(project: &Project, settings: &Settings, scans: &[PathBuf]) -> Result<Vec<Reading>> {
    let layout = Layout::open(project)?;
    let mut store = Store::open(project)?;
    let photocopied = store.is_photocopied(settings)?;
    // The same file must not be turned by two threads.
    let scans = unique(scans);

    let mut plan = Plan::default();
    if photocopied {
        plan = if layout.needs_grouping()? {
            group(&scans, &layout, settings, &mut store)?
        } else {
            let first = match settings.first_copy {
                // Until the codes are read, each scan is alone.
                None if layout.has_page_codes()? => Some(store.highest_copy()? + 1),
                first => first,
            };
            let copies = (0..scans.len()).map(|i| first.map(|first| first + i as i64));
            Plan {
                copies: copies.collect(),
                problems: HashMap::new(),
            }
        };
    }

    // Results are stored after each batch, so that few images are in memory.
    let batch = 4 * rayon::current_num_threads();
    let mut readings = Vec::with_capacity(scans.len());
    for (batch, start) in scans.chunks(batch).zip((0..).step_by(batch)) {
        let results = batch
            .par_iter()
            .zip(start..start + batch.len())
            .map(|(scan, i)| match plan.problems.get(&i) {
                Some(problem) => Ok(Err(problem.clone())),
                None => read(scan, &layout, settings),
            })
            .collect::<Result<Vec<_>>>()?;
        store.write(|writer| {
            for ((scan, result), i) in batch.iter().zip(results).zip(start..) {
                let outcome = match result {
                    Err(problem) => {
                        // Problems of the plan are already registered.
                        if !plan.problems.contains_key(&i) {
                            writer.failed(scan)?;
                        }
                        Outcome::Failed(problem)
                    }
                    Ok(reading) => {
                        let located = &reading.located;
                        let copy = if photocopied {
                            let first = plan.copies.get(i).copied().flatten();
                            writer.free_copy(located.page, first)?
                        } else {
                            0
                        };
                        Outcome::Read(Read {
                            page: located.page,
                            copy,
                            replaced: writer.page(scan, copy, &reading)?,
                            upside_down: located.upside_down,
                            error: located.error,
                        })
                    }
                };
                readings.push(Reading {
                    scan: scan.clone(),
                    kept_subject: None,
                    outcome,
                });
            }
            writer.changed()
        })?;
    }
    Ok(readings)
}

/// How to number photocopies, decided before the scans are read.
#[derive(Default)]
struct Plan {
    /// Copy number wanted for each scan.
    copies: Vec<Option<i64>>,
    /// Scans that must not be read.
    problems: HashMap<usize, Problem>,
}

/// Finds which pages belong to the same photocopy.
fn group(
    scans: &[PathBuf],
    layout: &Layout,
    settings: &Settings,
    store: &mut Store,
) -> Result<Plan> {
    let pages = scans
        .par_iter()
        .map(|scan| identify(scan, layout, settings))
        .collect::<Result<Vec<_>>>()?;
    let mut problems = HashMap::new();
    let mut identified = Vec::new();
    let mut indices = Vec::new();
    for (i, (scan, page)) in scans.iter().zip(pages).enumerate() {
        match page {
            Ok(page) => {
                identified.push((scan.clone(), page));
                indices.push(i);
            }
            Err(problem) => {
                problems.insert(i, problem);
            }
        }
    }
    // Blank pages are expected, for example between two sheets.
    let blank = |problem: &Problem| matches!(problem, Problem::MissingMarks { blank: true, .. });
    let mut unrecognized: Vec<usize> = problems
        .iter()
        .filter(|(_, problem)| !blank(problem))
        .map(|(i, _)| *i)
        .collect();
    unrecognized.sort_unstable();

    let first = |student| -> Result<i64> {
        match settings.first_copy {
            Some(first) => Ok(first),
            None => Ok(store.last_copy(student)?.unwrap_or(0) + 1),
        }
    };
    let strict = settings.grouping == Grouping::Strict && !unrecognized.is_empty();
    let copies = match settings.grouping {
        _ if strict => {
            let scans = unrecognized.iter().map(|i| scans[*i].clone());
            Err(GroupingError::Unrecognized(scans.collect()).into())
        }
        Grouping::Strict | Grouping::SkipUnrecognized => grouping::consecutive(&identified, first),
        Grouping::Increasing => Ok(grouping::increasing(&identified)),
        Grouping::File => identified
            .iter()
            .map(|(scan, _)| grouping::file_number(scan).map_err(Error::from))
            .collect(),
    };
    if settings.grouping == Grouping::File
        && let Ok(copies) = &copies
    {
        let mut seen = HashSet::new();
        for (((_, page), copy), i) in identified.iter().zip(copies).zip(&indices) {
            if !seen.insert((*page, *copy)) {
                problems.insert(*i, Problem::Duplicate);
                unrecognized.push(*i);
            }
        }
    }
    // Even if the scans cannot be grouped, the project tells which ones have a
    // problem.
    store.write(|writer| {
        let scans = unrecognized.iter().map(|i| &scans[*i]);
        scans
            .map(PathBuf::as_path)
            .try_for_each(|scan: &Path| writer.failed(scan))
    })?;
    let mut plan = Plan {
        copies: vec![None; scans.len()],
        problems,
    };
    for (i, copy) in indices.into_iter().zip(copies?) {
        plan.copies[i] = Some(copy);
    }
    Ok(plan)
}
