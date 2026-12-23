use std::{io::Cursor, path::Path};

use image::{DynamicImage, ImageFormat, RgbImage};

use crate::{
    Page, Problem, Result, Settings,
    bitmap::Bitmap,
    draw,
    geometry::{Corners, fit_marks},
    layout::{Layout, PageLayout},
    locate::{Located, find_marks, locate, read_digits},
    measure::{Darkness, Placement},
    scan,
};

/// What a scan tells about one box.
pub(crate) struct BoxReading {
    pub question: i64,
    pub answer: i64,
    pub corners: Corners,
    /// `None` if the box does not have to be measured.
    pub measure: Option<Measure>,
}

pub(crate) struct Measure {
    pub darkness: Darkness,
    /// Corners of the measured part of the box.
    pub corners: Corners,
    /// PNG image of the box.
    pub zoom: Option<Vec<u8>>,
}

pub(crate) struct DigitReading {
    pub number: i64,
    pub digit: i64,
    pub corners: Corners,
    pub darkness: Darkness,
}

pub(crate) struct NameField {
    pub corners: Corners,
    /// JPEG image of the name.
    pub image: Option<Vec<u8>>,
}

/// Everything read on a scan.
pub(crate) struct PageReading {
    pub located: Located,
    pub digits: Vec<DigitReading>,
    pub boxes: Vec<BoxReading>,
    pub name_field: Option<NameField>,
    /// JPEG image of the page with its boxes.
    pub report: Option<Vec<u8>>,
}

/// Recognizes the page on a scan, without measuring its boxes.
pub(crate) fn identify(
    path: &Path,
    layout: &Layout,
    settings: &Settings,
) -> Result<std::result::Result<Page, Problem>> {
    let scan = match open(path) {
        Ok(scan) => scan,
        Err(problem) => return Ok(Err(problem)),
    };
    let ink = scan::ink(&scan, settings);
    let marks = find_marks(&ink, &layout.reference, settings);
    let located = locate(&ink, &marks, layout, settings)?;
    Ok(located.map(|located| located.page))
}

/// Recognizes the page on a scan in each of several subjects.
pub(crate) fn identify_among(
    path: &Path,
    layouts: &[Layout],
    settings: &Settings,
) -> Result<Vec<Option<Page>>> {
    let Ok(scan) = open(path) else {
        return Ok(vec![None; layouts.len()]);
    };
    let ink = scan::ink(&scan, settings);
    let page = |layout: &Layout| {
        let marks = find_marks(&ink, &layout.reference, settings);
        let located = locate(&ink, &marks, layout, settings)?;
        Ok(located.ok().map(|located| located.page))
    };
    layouts.iter().map(page).collect()
}

/// Reads a scan. The file is turned if it is upside down, because the stored
/// positions are those of a page in the right direction.
pub(crate) fn read(
    path: &Path,
    layout: &Layout,
    settings: &Settings,
) -> Result<std::result::Result<PageReading, Problem>> {
    let scan = match open(path) {
        Ok(scan) => scan,
        Err(problem) => return Ok(Err(problem)),
    };
    let mut ink = scan::ink(&scan, settings);
    let mut image = scan.image;
    let marks = find_marks(&ink, &layout.reference, settings);
    let located = match locate(&ink, &marks, layout, settings)? {
        Ok(located) => located,
        Err(problem) => return Ok(Err(problem)),
    };
    drop(marks);
    let page = layout.page(located.page)?;
    if located.upside_down {
        scan::rotate_file(path)?;
        image = image.rotate180();
        ink.rotate180();
    }

    let placement = &located.placement;
    let name_field = page.name_field.map(|area| {
        let corners = placement.corners(&area);
        NameField {
            corners,
            image: crop(&image, &corners).and_then(|name| encode_jpeg(&name)),
        }
    });
    let digits = layout.reference.digits.iter().zip(&located.digits);
    let digits = digits
        .map(|(digit, darkness)| DigitReading {
            number: digit.number,
            digit: digit.digit,
            corners: placement.corners(&digit.area),
            darkness: *darkness,
        })
        .collect();

    let mut canvas = image.into_rgb8();
    draw::outline(&mut canvas, &located.marks, draw::BLUE);
    let boxes = read_boxes(&ink, &mut canvas, placement, &page, settings);
    let report = settings
        .report_images
        .then(|| encode_jpeg(&DynamicImage::ImageRgb8(canvas)))
        .flatten();
    Ok(Ok(PageReading {
        digits,
        boxes,
        name_field,
        report,
        located,
    }))
}

fn open(path: &Path) -> std::result::Result<scan::Scan, Problem> {
    scan::read(path).map_err(|message| Problem::Unreadable { message })
}

fn read_boxes(
    ink: &Bitmap,
    canvas: &mut RgbImage,
    placement: &Placement,
    page: &PageLayout,
    settings: &Settings,
) -> Vec<BoxReading> {
    let read = |answer: &crate::layout::AnswerBox| {
        let corners = placement.corners(&answer.area);
        let measure = answer.scanned.then(|| {
            let area = answer.area.scaled(settings.box_proportion);
            let darkness = placement.measure(ink, &area, answer.shape);
            let inner = placement.corners(&area);
            draw::outline(canvas, &corners, draw::BLUE);
            draw::outline(canvas, &inner, draw::PINK);
            Measure {
                darkness,
                corners: inner,
                zoom: zoom(canvas, &corners),
            }
        });
        BoxReading {
            question: answer.question,
            answer: answer.answer,
            corners,
            measure,
        }
    };
    page.boxes.iter().map(read).collect()
}

/// Image that explains how a scan was understood: its cleaned dark pixels, the
/// candidates for corner marks, the marks that were chosen, and the boxes.
pub fn diagnose(
    project: &amc_project::Project,
    settings: &Settings,
    path: &Path,
) -> Result<std::result::Result<RgbImage, Problem>> {
    let layout = Layout::open(project)?;
    let scan = match open(path) {
        Ok(scan) => scan,
        Err(problem) => return Ok(Err(problem)),
    };
    let mut ink = scan::ink(&scan, settings);
    let image = scan.image;
    let marks = find_marks(&ink, &layout.reference, settings);
    let located = locate(&ink, &marks, &layout, settings)?;

    let mut canvas = RgbImage::from_fn(image.width(), image.height(), |x, y| {
        let dark = marks.cleaned.get(x as usize, y as usize);
        image::Rgb([if dark { 0 } else { 255 }; 3])
    });
    for bounds in &marks.candidates {
        draw::rectangle(&mut canvas, bounds, draw::GREEN);
    }
    let placement = match &located {
        Err(Problem::MissingMarks { .. }) => return Ok(Ok(canvas)),
        Err(_) => {
            draw::outline(&mut canvas, &marks.corners, draw::RED);
            let fitted = fit_marks(&layout.reference.marks, &marks.corners);
            fitted.and_then(|(transform, _)| Placement::new(transform))
        }
        Ok(located) => {
            if located.upside_down {
                image::imageops::rotate180_in_place(&mut canvas);
                ink.rotate180();
            }
            draw::outline(&mut canvas, &located.marks, draw::RED);
            let page = layout.page(located.page)?;
            read_boxes(&ink, &mut canvas, &located.placement, &page, settings);
            Some(located.placement)
        }
    };
    if let Some(placement) = placement {
        let digits = read_digits(&ink, &placement, &layout.reference, settings);
        for (digit, darkness) in layout.reference.digits.iter().zip(digits) {
            let dark = darkness.ratio() > 0.5;
            let color = if dark { draw::PINK } else { draw::BLUE };
            draw::outline(&mut canvas, &placement.corners(&digit.area), color);
        }
    }
    Ok(Ok(canvas))
}

/// Rectangle around `corners`, inside an image: left, top, width and height.
fn bounds(corners: &Corners, (width, height): (u32, u32), margin: f64) -> Option<[u32; 4]> {
    let range = |values: [f64; 4], size: u32| {
        let min = values.into_iter().fold(f64::INFINITY, f64::min) - margin;
        let max = values.into_iter().fold(f64::NEG_INFINITY, f64::max) + margin;
        let min = min.clamp(0.0, f64::from(size)) as u32;
        let max = max.clamp(0.0, f64::from(size)) as u32;
        (max > min).then_some((min, max - min))
    };
    let (left, width) = range(corners.map(|p| p.x), width)?;
    let (top, height) = range(corners.map(|p| p.y), height)?;
    Some([left, top, width, height])
}

fn crop(image: &DynamicImage, corners: &Corners) -> Option<DynamicImage> {
    let [x, y, width, height] = bounds(corners, (image.width(), image.height()), 0.0)?;
    Some(image.crop_imm(x, y, width, height))
}

/// Image of a box, with a small margin.
fn zoom(canvas: &RgbImage, corners: &Corners) -> Option<Vec<u8>> {
    let [_, _, width, height] = bounds(corners, canvas.dimensions(), 0.0)?;
    let margin = f64::from((width + height) / 20);
    let [x, y, width, height] = bounds(corners, canvas.dimensions(), margin)?;
    let view = image::imageops::crop_imm(canvas, x, y, width, height).to_image();
    let mut png = Cursor::new(Vec::new());
    view.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

fn encode_jpeg(image: &DynamicImage) -> Option<Vec<u8>> {
    let mut jpeg = Vec::new();
    scan::write_jpeg(&mut jpeg, image, 85).ok()?;
    Some(jpeg)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;

    #[test]
    fn crops_stay_inside_the_image() {
        let corners = |left: f64, right: f64| {
            [(left, 5.0), (right, 5.0), (right, 9.5), (left, 9.5)].map(|(x, y)| Point::new(x, y))
        };
        assert_eq!(
            bounds(&corners(-3.0, 4.5), (20, 20), 1.0),
            Some([0, 4, 5, 6])
        );
        assert_eq!(bounds(&corners(30.0, 40.0), (20, 20), 1.0), None);
    }
}
