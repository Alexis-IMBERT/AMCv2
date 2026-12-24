//! Pages of PDF files as images.

use std::path::Path;

use hayro::{
    PixmapSettings, RenderCache, RenderSettings,
    hayro_interpret::{
        BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageData,
        ImageDrawProps, InterpreterCache, InterpreterSettings, Paint, SoftMask, font::GlyphRun,
        interpret_page,
    },
    hayro_syntax::{
        DecryptionError, Filter, LoadPdfError, Pdf, object::dict::keys::DECODE, page::Page,
    },
    kurbo::{Affine, BezPath, Rect, Shape},
    vello_cpu::color::palette::css::WHITE,
};
use image::{DynamicImage, GrayImage, ImageDecoder, ImageReader, RgbImage};

pub(crate) fn is_pdf(file: &[u8]) -> bool {
    // Some programs write a few bytes before the header.
    let start = &file[..file.len().min(1024)];
    start.windows(5).any(|bytes| bytes == b"%PDF-")
}

pub(crate) fn open(file: Vec<u8>, password: &str) -> Result<Pdf, String> {
    let file = std::sync::Arc::new(file);
    let mut pdf = Pdf::new_with_password(file.clone(), password);
    if matches!(pdf, Err(LoadPdfError::Decryption(_))) && !password.is_empty() {
        // The password of the project is not for this file.
        pdf = Pdf::new(file);
    }
    pdf.map_err(|error| match error {
        LoadPdfError::Decryption(DecryptionError::PasswordProtected) => {
            "a password is needed".into()
        }
        error => error.to_string(),
    })
}

/// Width and height of the pages of a PDF file, in points, as they are shown.
pub fn pdf_page_sizes(path: &Path) -> Result<Vec<(f64, f64)>, String> {
    let file = std::fs::read(path).map_err(|error| error.to_string())?;
    let pdf = open(file, "")?;
    let size = |page: &Page| {
        let (width, height) = page.render_dimensions();
        (width.into(), height.into())
    };
    Ok(pdf.pages().iter().map(size).collect())
}

/// Image of a page of a PDF file, from 1, at `density` pixels per inch.
pub fn draw_pdf_page(path: &Path, number: usize, density: f64) -> Result<DynamicImage, String> {
    let file = std::fs::read(path).map_err(|error| error.to_string())?;
    let pdf = open(file, "")?;
    let page = number.checked_sub(1).and_then(|i| pdf.pages().get(i));
    match draw(page.ok_or("this page does not exist")?, density)? {
        PageImage::Pixels(image) => Ok(image),
        PageImage::Jpeg(file) => crate::scan::decode(&file),
    }
}

/// Image of a page.
pub(crate) enum PageImage {
    /// Content of a JPEG file.
    Jpeg(Vec<u8>),
    Pixels(DynamicImage),
}

/// Returns the image that makes a page, as it is stored in the file, or draws
/// the page if it is not a single image.
pub(crate) fn page_image(page: &Page, density: f64) -> Result<PageImage, String> {
    let (width, height) = page.render_dimensions();
    if !(width >= 1.0 && height >= 1.0) {
        return Err("the page has no size".into());
    }
    let area = Rect::new(0.0, 0.0, width.into(), height.into());
    let mut finder = ScanFinder {
        page: area,
        scan: Scan::None,
    };
    let mut context = Context::new(
        to_kurbo(page),
        area,
        &InterpreterCache::new(),
        page.xref(),
        InterpreterSettings::default(),
    );
    interpret_page(page, &mut context, &mut finder);
    match finder.scan {
        Scan::Image(image) => Ok(image),
        _ => draw(page, density),
    }
}

fn to_kurbo(page: &Page) -> Affine {
    use hayro::hayro_interpret::util::TransformExt;

    page.initial_transform(true).to_kurbo()
}

fn draw(page: &Page, density: f64) -> Result<PageImage, String> {
    /// Protects the memory from huge pages: this is A4 paper at 640 dpi, or
    /// 160 MB while it is drawn.
    const MAX_PIXELS: f32 = 40e6;
    const MAX_SIDE: f32 = 12_000.0;

    let (width, height) = page.render_dimensions();
    let scale = (density as f32 / 72.0)
        .min(MAX_SIDE / width.max(height))
        .min((MAX_PIXELS / (width * height)).sqrt());
    let pixmap = hayro::render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    let (width, height) = (pixmap.width().into(), pixmap.height().into());
    let pixels = pixmap.data();
    // The background is opaque.
    let image = if pixels.iter().all(|p| p.r == p.g && p.g == p.b) {
        let gray = pixels.iter().map(|p| p.r).collect();
        GrayImage::from_raw(width, height, gray).map(DynamicImage::ImageLuma8)
    } else {
        let color = pixels.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        RgbImage::from_raw(width, height, color).map(DynamicImage::ImageRgb8)
    };
    image
        .map(PageImage::Pixels)
        .ok_or_else(|| "the page is empty".into())
}

/// Finds whether a page is only made of an image.
struct ScanFinder {
    page: Rect,
    scan: Scan,
}

enum Scan {
    /// Nothing is drawn yet.
    None,
    Image(PageImage),
    /// The page must be drawn.
    Other,
}

/// Whether an area is nearly the whole page.
fn covers(page: Rect, area: Rect) -> bool {
    page.intersect(area).area() >= 0.9 * page.area()
}

impl<'a> Device<'a> for ScanFinder {
    fn draw_path(&mut self, _: &BezPath, props: DrawProps<'a>, _: &DrawMode) {
        // Some programs paint the background first.
        let white = matches!(props.paint, Paint::Color(c) if c.to_rgba().to_rgba8() == [255; 4]);
        if !(white && matches!(self.scan, Scan::None)) {
            self.scan = Scan::Other;
        }
    }

    fn push_clip_path(&mut self, clip: &ClipPath) {
        if !covers(self.page, clip.path.bounding_box()) {
            self.scan = Scan::Other;
        }
    }

    fn push_transparency_group(
        &mut self,
        opacity: f32,
        mask: Option<SoftMask<'a>>,
        blend_mode: BlendMode,
        _: bool,
        _: bool,
    ) {
        if opacity < 1.0 || mask.is_some() || blend_mode != BlendMode::Normal {
            self.scan = Scan::Other;
        }
    }

    fn draw_glyph_run(&mut self, _: &GlyphRun<'_, 'a>, _: DrawProps<'a>, mode: &DrawMode) {
        // Scanners add the text they recognize, without showing it.
        if !matches!(mode, DrawMode::Invisible) {
            self.scan = Scan::Other;
        }
    }

    fn draw_image(&mut self, image: Image<'a, '_>, props: ImageDrawProps<'a>) {
        let size = Rect::new(0.0, 0.0, image.width().into(), image.height().into());
        let placed = props.transform.transform_rect_bbox(size);
        let previous = std::mem::replace(&mut self.scan, Scan::Other);
        if let Image::Raster(image) = image
            && matches!(previous, Scan::None)
            && covers(self.page, placed)
            && covers(placed, self.page)
            && props.soft_mask.is_none()
            && props.blend_mode == BlendMode::Normal
            && let Some(turns) = quarter_turns(props.transform)
            && let Some(image) = extract(&image, turns)
        {
            self.scan = Scan::Image(image);
        }
    }

    fn pop_clip(&mut self) {}

    fn pop_transparency_group(&mut self) {}
}

/// Number of clockwise quarter turns of a transform, unless it is something
/// else than a rotation and a change of scale.
fn quarter_turns(transform: Affine) -> Option<u8> {
    let [a, b, c, d, _, _] = transform.as_coeffs();
    let small = 0.001 * (a.abs() + b.abs() + c.abs() + d.abs());
    let sign = |value: f64| match value {
        v if v > small => 1,
        v if v < -small => -1,
        _ => 0,
    };
    match [a, b, c, d].map(sign) {
        [1, 0, 0, 1] => Some(0),
        [0, 1, -1, 0] => Some(1),
        [-1, 0, 0, -1] => Some(2),
        [0, -1, 1, 0] => Some(3),
        _ => None,
    }
}

fn extract(image: &hayro::hayro_interpret::RasterImage, turns: u8) -> Option<PageImage> {
    let stream = image.stream();
    if turns == 0
        && matches!(stream.filters().as_slice(), [Filter::DctDecode])
        && !stream.dict().contains_key(DECODE)
        && let data = stream.raw_data().into_owned()
        && is_plain_jpeg(&data, image.width(), image.height())
    {
        return Some(PageImage::Jpeg(data));
    }
    let mut pixels = None;
    image.with_rgba(
        |image, alpha| {
            // What is behind the image would be seen.
            if alpha.is_none() {
                pixels =
                    match image {
                        ImageData::Rgb(i) => RgbImage::from_raw(i.width, i.height, i.data)
                            .map(DynamicImage::ImageRgb8),
                        ImageData::Luma(i) => GrayImage::from_raw(i.width, i.height, i.data)
                            .map(DynamicImage::ImageLuma8),
                    };
            }
        },
        None,
    );
    let pixels = pixels?;
    Some(PageImage::Pixels(match turns {
        0 => pixels,
        1 => pixels.rotate90(),
        2 => pixels.rotate180(),
        _ => pixels.rotate270(),
    }))
}

/// Whether an image keeps the same meaning out of its PDF file.
fn is_plain_jpeg(data: &[u8], width: u32, height: u32) -> bool {
    let reader = ImageReader::with_format(std::io::Cursor::new(data), image::ImageFormat::Jpeg);
    let Ok(mut decoder) = reader.into_decoder() else {
        return false;
    };
    decoder.dimensions() == (width, height)
        // Not for printing colors, whose conversion is not the same everywhere.
        && matches!(
            decoder.original_color_type(),
            image::ExtendedColorType::L8 | image::ExtendedColorType::Rgb8
        )
        && decoder.orientation().is_ok_and(|o| o == image::metadata::Orientation::NoTransforms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_files_with_a_password() {
        let file = include_bytes!("../tests/fixtures/password.pdf").to_vec();
        assert!(is_pdf(&file));
        assert_eq!(open(file.clone(), "s€cret").unwrap().pages().len(), 1);
        for wrong in ["", "secret"] {
            let error = open(file.clone(), wrong).err();
            assert_eq!(error.as_deref(), Some("a password is needed"));
        }
    }

    #[test]
    fn finds_quarter_turns() {
        for (angle, turns) in [(0.0, 0), (90.0, 1), (180.0, 2), (270.0, 3)] {
            let turn = Affine::rotate(f64::to_radians(angle));
            assert_eq!(quarter_turns(turn.then_scale(2.0)), Some(turns));
        }
        assert_eq!(quarter_turns(Affine::rotate(0.01)), None);
        assert_eq!(quarter_turns(Affine::FLIP_Y), None);
    }
}
