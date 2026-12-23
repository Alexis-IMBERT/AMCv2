use crate::{
    Page, Problem, Result, Settings,
    bitmap::Bitmap,
    components::{Bounds, outlines},
    geometry::{Corners, Point, fit_marks, fit_three_marks},
    layout::{Layout, PageLayout, Shape},
    measure::{Darkness, Placement},
};

/// Corner marks found on a scan.
pub(crate) struct Marks {
    /// Scan without dust nor small holes.
    pub cleaned: Bitmap,
    /// Outlines with the size of a mark.
    pub candidates: Vec<Bounds>,
    pub corners: Corners,
    /// Whether nothing was found outside the margins.
    pub blank: bool,
}

/// Page recognized on a scan.
pub(crate) struct Located {
    pub page: Page,
    /// Marks and position of the page, once the scan is in the right direction.
    pub marks: Corners,
    pub placement: Placement,
    pub error: f64,
    pub upside_down: bool,
    /// Measures of the digits of the reference page.
    pub digits: Vec<Darkness>,
}

pub(crate) fn find_marks(ink: &Bitmap, layout: &PageLayout, settings: &Settings) -> Marks {
    /// Part of the width and of the height in each margin.
    const MARGIN: f64 = 0.1;

    let (width, height) = (ink.width() as f64, ink.height() as f64);
    let scale = (width / layout.width + height / layout.height) / 2.0;
    let target = layout.mark_diameter * scale;
    let min = target * (1.0 - settings.mark_tolerance.0);
    let max = target * (1.0 + settings.mark_tolerance.1);

    let mut cleaned = ink.clone();
    let mean = (min + max) / 2.0;
    cleaned.close(1 + (mean / 20.0) as usize);
    cleaned.open(1 + (mean / 8.0) as usize);

    let mut corners = [
        Point::new(width, height),
        Point::new(0.0, height),
        Point::new(0.0, 0.0),
        Point::new(width, 0.0),
    ];
    let mut candidates = Vec::new();
    let mut blank = true;
    for bounds in outlines(&cleaned) {
        let [x, y, w, h] = [bounds.x, bounds.y, bounds.width, bounds.height].map(f64::from);
        if x + w > width * MARGIN
            && x < width * (1.0 - MARGIN)
            && y + h > height * MARGIN
            && y < height * (1.0 - MARGIN)
        {
            blank = false;
        }
        let size = min..=max;
        if size.contains(&w) && size.contains(&h) {
            candidates.push(bounds);
            let center = Point::new(x + (w - 1.0) / 2.0, y + (h - 1.0) / 2.0);
            let sum = |p: Point| p.x + p.y;
            let difference = |p: Point| p.x - p.y;
            if sum(center) < sum(corners[0]) {
                corners[0] = center;
            }
            if sum(center) > sum(corners[2]) {
                corners[2] = center;
            }
            if difference(center) > difference(corners[1]) {
                corners[1] = center;
            }
            if difference(center) < difference(corners[3]) {
                corners[3] = center;
            }
        }
    }
    Marks {
        cleaned,
        candidates,
        corners,
        blank,
    }
}

/// Tells which page of the subject is on a scan, whatever its direction.
pub(crate) fn locate(
    ink: &Bitmap,
    marks: &Marks,
    layout: &Layout,
    settings: &Settings,
) -> Result<std::result::Result<Located, Problem>> {
    let found = marks.candidates.len();
    if found < if settings.three_marks { 3 } else { 4 } {
        return Ok(Err(Problem::MissingMarks {
            found,
            blank: marks.blank,
        }));
    }
    let reference = &layout.reference;
    let [a, b, c, d] = marks.corners;
    let mut problem = None;
    for (corners, upside_down) in [([a, b, c, d], false), ([c, d, a, b], true)] {
        let all = fit_marks(&reference.marks, &corners);
        let three = || fit_three_marks(&reference.marks, &corners).map(|t| (t, 0.0));
        for three_marks in [false, true] {
            let fitted = match three_marks {
                false => all,
                true if settings.three_marks => three(),
                true => None,
            };
            let Some((transform, error)) = fitted else {
                continue;
            };
            let Some(mut placement) = Placement::new(transform) else {
                continue;
            };
            let digits = read_digits(ink, &placement, reference, settings);
            let [student, page, check] = [1, 2, 3].map(|n| number(reference, &digits, n));
            let page = Page { student, page };
            if !layout.exists(page, check)? {
                // The first attempt is the most likely to be right.
                problem.get_or_insert(Problem::UnknownPage { page, check });
                continue;
            }
            let (width, height) = (ink.width(), ink.height());
            let mut marks = corners;
            if upside_down {
                let rotated = transform.rotated180(width, height);
                let Some(rotated) = Placement::new(rotated) else {
                    continue;
                };
                placement = rotated;
                let last = Point::new(width as f64 - 1.0, height as f64 - 1.0);
                marks = corners.map(|corner| last - corner);
            }
            return Ok(Ok(Located {
                page,
                marks,
                placement,
                error,
                upside_down,
                digits,
            }));
        }
    }
    Ok(Err(problem.unwrap_or(Problem::MissingMarks {
        found,
        blank: marks.blank,
    })))
}

pub(crate) fn read_digits(
    ink: &Bitmap,
    placement: &Placement,
    layout: &PageLayout,
    settings: &Settings,
) -> Vec<Darkness> {
    let measure = |digit: &crate::layout::Digit| {
        let area = digit.area.scaled(settings.box_proportion);
        placement.measure(ink, &area, Shape::Rectangle)
    };
    layout.digits.iter().map(measure).collect()
}

/// Reads one of the binary numbers, starting with its most significant digit.
fn number(layout: &PageLayout, darkness: &[Darkness], number: i64) -> i64 {
    let digits = layout.digits.iter().zip(darkness);
    digits
        .filter(|(digit, _)| digit.number == number)
        .fold(0i64, |value, (_, darkness)| {
            value.wrapping_mul(2) + i64::from(darkness.ratio() > 0.5)
        })
}
