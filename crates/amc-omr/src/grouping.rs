use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use crate::{GroupingError, Page};

/// Page recognized on a scan.
pub(crate) type Identified = (PathBuf, Page);

/// Gives a copy number to pages when the pages of a copy follow each other.
/// `first` is the number of the first copy of each sheet.
pub(crate) fn consecutive<E: From<GroupingError>>(
    scans: &[Identified],
    first: impl Fn(i64) -> Result<i64, E>,
) -> Result<Vec<i64>, E> {
    // Last copy of each page, for each sheet.
    let mut copies: BTreeMap<i64, BTreeMap<i64, i64>> = BTreeMap::new();
    let mut result = Vec::with_capacity(scans.len());
    for (scan, Page { student, page }) in scans {
        let start = match copies.get(student) {
            // All pages start with the same number.
            Some(pages) if !pages.contains_key(page) => first(*student)?,
            Some(_) => 0,
            None => first(*student)?,
        };
        let pages = copies.entry(*student).or_default();
        let copy = pages.get(page).map_or(start, |copy| copy + 1);
        pages.insert(*page, copy);
        if pages.values().any(|other| *other > copy) {
            return Err(E::from(GroupingError::TooLate {
                scan: scan.clone(),
                student: *student,
                page: *page,
            }));
        }
        result.push(copy);
    }
    let unequal: Vec<i64> = copies
        .iter()
        .filter(|(_, pages)| {
            let mut copies = pages.values();
            let first = copies.next();
            copies.any(|copy| Some(copy) != first)
        })
        .map(|(student, _)| *student)
        .collect();
    if unequal.is_empty() {
        Ok(result)
    } else {
        Err(E::from(GroupingError::UnequalCopies(unequal)))
    }
}

/// Gives a copy number to pages when a copy starts with a new sheet, or with a
/// page number that does not increase.
pub(crate) fn increasing(scans: &[Identified]) -> Vec<i64> {
    let mut copies: BTreeMap<i64, i64> = BTreeMap::new();
    let mut previous: Option<Page> = None;
    let mut result = Vec::with_capacity(scans.len());
    for (_, page) in scans {
        let same = previous.is_some_and(|p| p.student == page.student && p.page < page.page);
        let copy = copies.entry(page.student).or_default();
        *copy += i64::from(!same);
        result.push(*copy);
        previous = Some(*page);
    }
    result
}

/// Number of the original file, written at the start of the scan names when
/// they are imported in the project.
pub(crate) fn file_number(scan: &Path) -> Result<i64, GroupingError> {
    scan.file_name()
        .and_then(|name| name.to_str()?.split_once('_')?.0.parse().ok())
        .filter(|number| *number >= 0)
        .ok_or_else(|| GroupingError::NoFileNumber(scan.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scans(pages: &[(i64, i64)]) -> Vec<Identified> {
        let scan = |(i, (student, page)): (usize, &(i64, i64))| {
            let page = Page {
                student: *student,
                page: *page,
            };
            (format!("{i}.png").into(), page)
        };
        pages.iter().enumerate().map(scan).collect()
    }

    fn group(pages: &[(i64, i64)]) -> Result<Vec<i64>, GroupingError> {
        // Sheet 2 already has 4 copies.
        consecutive(&scans(pages), |student| {
            Ok(if student == 2 { 5 } else { 1 })
        })
    }

    #[test]
    fn groups_consecutive_pages() {
        let pages = [
            (1, 1),
            (1, 2),
            (2, 1),
            (2, 2),
            (1, 2),
            (1, 1),
            (2, 1),
            (2, 2),
        ];
        assert_eq!(group(&pages), Ok(vec![1, 1, 5, 5, 2, 2, 6, 6]));
        assert_eq!(group(&[]), Ok(vec![]));
        assert_eq!(
            group(&[(1, 1), (1, 1), (1, 2)]),
            Err(GroupingError::TooLate {
                scan: "2.png".into(),
                student: 1,
                page: 2
            })
        );
        assert_eq!(
            group(&[(1, 1), (1, 2), (1, 1), (2, 1)]),
            Err(GroupingError::UnequalCopies(vec![1]))
        );
    }

    #[test]
    fn groups_increasing_pages() {
        let pages = [(1, 1), (1, 3), (1, 2), (2, 1), (1, 3), (1, 3), (2, 2)];
        assert_eq!(increasing(&scans(&pages)), [1, 1, 2, 1, 3, 4, 2]);
    }

    #[test]
    fn reads_file_numbers() {
        assert_eq!(file_number(Path::new("scans/12_a_3.png")), Ok(12));
        for name in ["a_3.png", "12.png", "-1_a.png", ""] {
            assert!(file_number(Path::new(name)).is_err(), "{name}");
        }
    }
}
