//! Drawing of the pages in a PDF file.

use std::{io::Cursor, path::Path, sync::Arc};

use image::{
    DynamicImage, GenericImage, ImageFormat, Rgba, codecs::jpeg::JpegEncoder, imageops::FilterType,
};
use krilla::{
    Document, SerializeSettings,
    configure::{ConfigurationBuilder, PdfVersion},
    geom::{PathBuilder, Rect, Size},
    image::Image,
    metadata::Metadata,
    page::PageSettings,
    paint::Stroke,
    pdf::{Pdf, PdfDocument},
    surface::Surface,
};

use super::{
    Annotation, Color, ScanFormat,
    geometry::{Area, Matrix},
    plan::{Background, Drawn, DrawnKind, Header, Page, Paper, Place, Side},
    text::{Block, Writer, fill, paint},
};

/// Between a text and the side of the paper, in points.
const MARGIN: f64 = 5.0 / 25.4 * 72.0;
/// Between the header and the sides of the paper, in points.
const HEADER_MARGIN: f64 = 3.0 / 25.4 * 72.0;
/// Around the text of the header, in widths of an "m".
const HEADER_PADDING: f64 = 0.5;
const HEADER_OPACITY: f32 = 0.95;

/// Documents whose pages are added to the sheets.
pub struct Artist<'a> {
    pub annotation: &'a Annotation,
    pub paper: Paper,
    pub subject: Option<Source>,
    pub solution: Option<Source>,
}

/// A PDF file that was already made.
pub struct Source {
    document: PdfDocument,
    /// Size of the pages, in points.
    pages: Vec<(f32, f32)>,
    recent: bool,
}

impl Source {
    /// `None` if the file does not exist.
    pub fn open(path: &Path) -> Result<Option<Self>, String> {
        let bytes = match std::fs::read(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            bytes => bytes.map_err(|error| error.to_string())?,
        };
        let pdf = Pdf::new(bytes).map_err(|_| "this is not a PDF file".to_owned())?;
        let pages = pdf.pages().iter().map(|page| page.render_dimensions());
        Ok(Some(Self {
            pages: pages.collect(),
            // From 0 for PDF 1.0 to 7 for PDF 1.7, then 8 for PDF 2.0.
            recent: pdf.version() as u8 > 7,
            document: PdfDocument::new(Arc::new(pdf)),
        }))
    }
}

/// A scan ready to be added to a file.
pub struct Scan {
    image: Image,
    /// Size of the original, in pixels.
    width: f64,
    height: f64,
}

/// Something is missing for a page.
#[derive(Debug)]
pub enum Missing {
    /// The page does not exist in the file of the subject or of the solution.
    Page(i64),
    /// No font was found for a text.
    Font,
}

impl Artist<'_> {
    /// `about` is the title and the description. By default, the file says
    /// nothing about itself.
    pub fn document(&self, about: Option<(String, String)>) -> Document {
        let sources = [&self.subject, &self.solution];
        let recent = sources.into_iter().flatten().any(|source| source.recent);
        let version = if recent {
            PdfVersion::Pdf20
        } else {
            PdfVersion::Pdf17
        };
        // Without a validator, all versions are possible.
        let configuration = ConfigurationBuilder::new().with_version(version).finish();
        let mut document = Document::new_with(SerializeSettings {
            configuration: configuration.unwrap_or_default(),
            enable_tagging: false,
            ..Default::default()
        });
        let Some((title, description)) = about else {
            return document;
        };
        let creator = concat!("AMCv2 ", env!("CARGO_PKG_VERSION"));
        let mut metadata = Metadata::new().title(title).creator(creator.into());
        if !description.is_empty() {
            metadata = metadata.description(description);
        }
        document.set_metadata(metadata);
        document
    }

    /// Reads a scan and makes it smaller. What is hidden is not in the result.
    pub fn scan(
        &self,
        path: &Path,
        hidden: &[Area],
        position: Option<Matrix>,
    ) -> Result<Scan, String> {
        let mut image = amc_omr::open_scan(path)?;
        let (width, height) = (image.width(), image.height());
        if width == 0 || height == 0 {
            return Err("the image is empty".into());
        }
        for area in hidden {
            let position = position.unwrap_or_else(|| self.position(width.into(), height.into()));
            hide(&mut image, area, position);
        }
        let ratio = |largest: Option<u32>, side: u32| {
            largest.map_or(1.0, |largest| f64::from(largest) / f64::from(side))
        };
        let (largest_width, largest_height) = self.annotation.largest_scan;
        let factor = ratio(largest_width, width).min(ratio(largest_height, height));
        let image = if factor < 1.0 {
            let side = |side: u32| ((f64::from(side) * factor).round() as u32).max(1);
            shades(image).resize_exact(side(width), side(height), FilterType::Triangle)
        } else {
            shades(image)
        };
        let mut file = Vec::new();
        match self.annotation.scan_format {
            ScanFormat::Jpeg(quality) => {
                image.write_with_encoder(JpegEncoder::new_with_quality(&mut file, quality))
            }
            ScanFormat::Png => image.write_to(&mut Cursor::new(&mut file), ImageFormat::Png),
        }
        .map_err(|error| error.to_string())?;
        // A scan in black and white is often smaller as it is.
        let original = std::fs::read(path).ok().filter(|_| hidden.is_empty());
        let smaller = original.filter(|original| {
            original.len() <= file.len()
                && image::guess_format(original).is_ok_and(|format| format == ImageFormat::Png)
        });
        let image = match (smaller, self.annotation.scan_format) {
            (Some(original), _) => Image::from_png(original.into(), true),
            (None, ScanFormat::Jpeg(_)) => Image::from_jpeg(file.into(), true),
            (None, ScanFormat::Png) => Image::from_png(file.into(), true),
        }?;
        Ok(Scan {
            image,
            width: width.into(),
            height: height.into(),
        })
    }

    /// Position of the subject on a scan that is not located.
    fn position(&self, width: f64, height: f64) -> Matrix {
        Matrix::scale(width / self.paper.width, height / self.paper.height)
    }

    /// Adds a page to a document. `header` is for a page without its own.
    pub fn draw(
        &self,
        document: &mut Document,
        page: &Page,
        header: Option<&Header>,
        scan: Option<&Scan>,
        writer: &mut Writer,
    ) -> Result<(), Missing> {
        let points = 72.0 / self.paper.density;
        let (width, height) = (self.paper.width * points, self.paper.height * points);
        let on_paper = Matrix::scale(points, points);
        let source = match &page.background {
            Background::Scan(..) => None,
            Background::Subject(number) => Some((&self.subject, *number)),
            Background::Solution(number) => Some((&self.solution, *number)),
        };
        let source = match source {
            None => None,
            Some((source, number)) => {
                let index = usize::try_from(number - 1).ok();
                let found = index.zip(source.as_ref()).and_then(|(index, source)| {
                    let (width, height) = *source.pages.get(index)?;
                    Some((source, index, Size::from_wh(width, height)?))
                });
                Some(found.ok_or(Missing::Page(number))?)
            }
        };
        let settings = PageSettings::from_wh(width as f32, height as f32);
        let mut new_page = document.start_page_with(settings.unwrap_or_default());
        let mut surface = new_page.surface();
        if let Some((source, index, size)) = source {
            surface.draw_pdf_page(&source.document, size, index);
        }
        let mut matrix = on_paper;
        if let Some(scan) = scan {
            let factor = (width / scan.width).min(height / scan.height);
            let size = Size::from_wh((scan.width * factor) as f32, (scan.height * factor) as f32);
            if let Some(size) = size {
                surface.draw_image(scan.image.clone(), size);
            }
            let position = match &page.background {
                Background::Scan(_, Some(position)) => *position,
                // The page was filled by hand: the scan is not located.
                _ => self.position(scan.width, scan.height),
            };
            matrix = position.scaled(factor);
        }
        self.annotate(&mut surface, page, matrix, writer)?;
        if let Some(header) = page.header.as_ref().or(header) {
            let matrix = if header.area.is_some() {
                matrix
            } else {
                on_paper
            };
            let area = header.area.unwrap_or_else(|| {
                let margin = HEADER_MARGIN / points;
                Area {
                    left: margin,
                    right: self.paper.width - margin,
                    top: margin,
                    bottom: self.paper.height - margin,
                }
            });
            self.header(&mut surface, &header.paragraphs, &area, matrix, writer)?;
        }
        surface.finish();
        new_page.finish();
        Ok(())
    }

    fn annotate(
        &self,
        surface: &mut Surface,
        page: &Page,
        matrix: Matrix,
        writer: &mut Writer,
    ) -> Result<(), Missing> {
        surface.push_transform(&matrix.to_krilla());
        let unit = matrix.unit();
        for shape in &page.shapes {
            draw_shape(surface, shape, self.annotation.line_width * unit);
        }
        for text in &page.texts {
            let block = self.block(&text.content, unit, None, writer)?;
            let Some(ink) = block.ink else {
                continue;
            };
            let color = text.color.unwrap_or(self.annotation.color);
            let middle = |y: f64| y - ink.center().1;
            match &text.place {
                Place::Margin(side, y) => {
                    let x = matrix.margin(*side, *y, &self.paper, MARGIN);
                    let x = match side {
                        Side::Left => x - ink.left,
                        Side::Right => x - ink.right,
                    };
                    block.draw(surface, x, middle(*y), color);
                }
                Place::At(x, y) => {
                    block.draw(surface, x - ink.left, middle(*y), color);
                }
                Place::Inside(area) => {
                    let ratio = (area.width() / ink.width()).min(area.height() / ink.height());
                    let block = self.block(&text.content, unit * ratio, None, writer)?;
                    if let Some(ink) = block.ink {
                        let (x, y) = (area.center(), ink.center());
                        block.draw(surface, x.0 - y.0, x.1 - y.1, color);
                    }
                }
            }
        }
        surface.pop();
        Ok(())
    }

    fn header(
        &self,
        surface: &mut Surface,
        paragraphs: &[(String, Option<Color>)],
        area: &Area,
        matrix: Matrix,
        writer: &mut Writer,
    ) -> Result<(), Missing> {
        let unit = matrix.unit();
        let mut blocks = Vec::new();
        let mut ink: Option<Area> = None;
        let mut height = 0.0;
        for (text, color) in paragraphs {
            let block = self.block(text, unit, Some(area.width()), writer)?;
            if let Some(own) = block.ink {
                let own = Area {
                    top: own.top + height,
                    bottom: own.bottom + height,
                    ..own
                };
                ink = Some(ink.map_or(own, |ink| ink.with(&own)));
            }
            let next = height + block.height;
            blocks.push((block, height, color.unwrap_or(self.annotation.color)));
            height = next;
        }
        let Some(ink) = ink else {
            return Ok(());
        };
        let letter = self.block("m", unit, None, writer)?;
        let padding = letter.ink.map_or(0.0, |ink| ink.width()) * HEADER_PADDING;
        // Each paragraph is against the same side.
        let x = |ink: &Area| {
            if self.annotation.right_to_left {
                area.right - ink.right
            } else {
                area.left - ink.left
            }
        };
        let widest = blocks.iter().filter_map(|(block, ..)| block.ink);
        let width = widest.map(|ink| ink.width()).fold(0.0, f64::max);
        let left = if self.annotation.right_to_left {
            area.right - width
        } else {
            area.left
        };
        let y = area.top - ink.top;
        surface.push_transform(&matrix.to_krilla());
        let behind = Area {
            left: left - padding,
            right: left + width + padding,
            top: y + ink.top - padding,
            bottom: y + ink.bottom + padding,
        };
        // The text can be read over the scan.
        surface.set_stroke(None);
        surface.set_fill(Some(fill(Color::WHITE, HEADER_OPACITY)));
        draw_rectangle(surface, &behind);
        for (block, top, color) in &blocks {
            if let Some(ink) = &block.ink {
                block.draw(surface, x(ink), y + top, *color);
            }
        }
        surface.pop();
        Ok(())
    }

    /// Text with the size of the font multiplied by `scale`.
    fn block(
        &self,
        text: &str,
        scale: f64,
        width: Option<f64>,
        writer: &mut Writer,
    ) -> Result<Block, Missing> {
        let font = &self.annotation.font;
        let block = writer.block(text, font, font.size * scale, width);
        if block.ink.is_none() && !text.trim().is_empty() {
            return Err(Missing::Font);
        }
        Ok(block)
    }
}

/// Replaces a part of a scan with a crossed white rectangle.
fn hide(image: &mut DynamicImage, area: &Area, position: Matrix) {
    let line = 1.5 * position.unit();
    let (width, height) = (area.width(), area.height());
    let corners = [
        (area.left - line, area.top - line),
        (area.right + line, area.top - line),
        (area.left - line, area.bottom + line),
        (area.right + line, area.bottom + line),
    ]
    .map(|corner| position.apply(corner));
    // Pixels between the smallest and the largest coordinates.
    let range = |coordinates: [f64; 4], size: u32| {
        let first = coordinates.into_iter().fold(f64::INFINITY, f64::min);
        let last = coordinates.into_iter().fold(0.0, f64::max);
        first.floor() as u32..(last.ceil() as u32).min(size)
    };
    let columns = range(corners.map(|corner| corner.0), image.width());
    let rows = range(corners.map(|corner| corner.1), image.height());
    for row in rows {
        for column in columns.clone() {
            let (x, y) = position.invert((f64::from(column) + 0.5, f64::from(row) + 0.5));
            let (x, y) = (x - area.left, y - area.top);
            let outside = (-x).max(x - width).max(-y).max(y - height);
            if outside > line {
                continue;
            }
            let diagonal = |y: f64| (x * height - y * width).abs() / width.hypot(height);
            let level = if outside > -line {
                0
            } else if diagonal(y).min(diagonal(height - y)) < line {
                128
            } else {
                255
            };
            image.put_pixel(column, row, Rgba([level, level, level, 255]));
        }
    }
}

/// Gray image if there is no color, with 8 bits by level.
fn shades(image: DynamicImage) -> DynamicImage {
    match image {
        DynamicImage::ImageLuma8(_) | DynamicImage::ImageRgb8(_) => image,
        image if image.color().has_color() => image.to_rgb8().into(),
        image => image.to_luma8().into(),
    }
}

fn draw_shape(surface: &mut Surface, shape: &Drawn, line_width: f64) {
    let Area {
        left,
        right,
        top,
        bottom,
    } = shape.area;
    if let DrawnKind::Filled = shape.kind {
        surface.set_stroke(None);
        surface.set_fill(Some(fill(shape.color, 1.0)));
        draw_rectangle(surface, &shape.area);
        return;
    }
    surface.set_fill(None);
    surface.set_stroke(Some(Stroke {
        paint: paint(shape.color),
        width: line_width as f32,
        ..Default::default()
    }));
    let mut path = PathBuilder::new();
    match shape.kind {
        DrawnKind::Circle => {
            let radius = shape.area.width().hypot(shape.area.height()) / 2.0;
            add_circle(&mut path, shape.area.center(), radius);
        }
        DrawnKind::Cross => {
            path.move_to(left as f32, top as f32);
            path.line_to(right as f32, bottom as f32);
            path.move_to(left as f32, bottom as f32);
            path.line_to(right as f32, top as f32);
        }
        DrawnKind::Outline | DrawnKind::Filled => {
            draw_rectangle(surface, &shape.area);
            return;
        }
    }
    if let Some(path) = path.finish() {
        surface.draw_path(&path);
    }
}

fn draw_rectangle(surface: &mut Surface, area: &Area) {
    let [left, top, right, bottom] =
        [area.left, area.top, area.right, area.bottom].map(|side| side as f32);
    let mut path = PathBuilder::new();
    if let Some(rectangle) = Rect::from_ltrb(left, top, right, bottom) {
        path.push_rect(rectangle);
    }
    if let Some(path) = path.finish() {
        surface.draw_path(&path);
    }
}

/// Four curves are nearly a circle, up to 0.03 % of the radius.
fn add_circle(path: &mut PathBuilder, (x, y): (f64, f64), radius: f64) {
    const CONTROL: f64 = 0.552_284_749_830_793_4;

    let point = |dx: f64, dy: f64| ((x + dx * radius) as f32, (y + dy * radius) as f32);
    let start = point(1.0, 0.0);
    path.move_to(start.0, start.1);
    for (c, s) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
        let first = point(c - CONTROL * s, s + CONTROL * c);
        let second = point(CONTROL * c - s, CONTROL * s + c);
        let end = point(-s, c);
        path.cubic_to(first.0, first.1, second.0, second.1, end.0, end.1);
    }
    path.close();
}
