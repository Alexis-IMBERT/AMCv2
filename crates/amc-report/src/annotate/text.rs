//! Lines of text on the paper.

use std::{borrow::Cow, collections::HashMap, sync::Arc};

use krilla::{
    geom::{Point, Transform},
    num::NormalizedF32,
    paint::Fill,
    surface::Surface,
    text::{GlyphId, KrillaGlyph, Tag},
};
use parley::{
    FontContext, FontFamily, FontFamilyName, FontStyle, FontWeight, GenericFamily, LayoutContext,
    StyleProperty,
};
use skrifa::{
    FontRef, MetadataProvider,
    instance::{NormalizedCoord, Size},
};

use super::{Color, Font, geometry::Area};

/// Finds the fonts of the system and draws with them.
pub struct Writer {
    fonts: FontContext,
    layouts: LayoutContext<()>,
    embedded: HashMap<(u64, u32), Option<krilla::text::Font>>,
}

/// A text whose lines are placed.
pub struct Block {
    text: String,
    runs: Vec<Run>,
    /// Width of the longest line.
    pub width: f64,
    pub height: f64,
    /// Area covered with ink. `None` without a visible character.
    pub ink: Option<Area>,
}

struct Run {
    font: krilla::text::Font,
    size: f32,
    start: Point,
    glyphs: Vec<KrillaGlyph>,
}

impl Writer {
    pub fn new() -> Self {
        Self {
            fonts: FontContext::new(),
            layouts: LayoutContext::new(),
            embedded: HashMap::new(),
        }
    }

    /// Places the lines of a text, with another size than that of the font.
    /// The lines longer than `width` are cut between words.
    pub fn block(&mut self, text: &str, font: &Font, size: f64, width: Option<f64>) -> Block {
        let mut builder = self
            .layouts
            .ranged_builder(&mut self.fonts, text, 1.0, false);
        // Another font replaces the one that is not installed, or that does
        // not have a character.
        let names = font.family.split(',').map(str::trim);
        let names = names.filter(|name| !name.is_empty());
        let mut families: Vec<_> = names.map(family).collect();
        families.push(FontFamilyName::Generic(GenericFamily::Serif));
        builder.push_default(StyleProperty::FontFamily(FontFamily::List(families.into())));
        builder.push_default(StyleProperty::FontSize(size as f32));
        if font.bold {
            builder.push_default(StyleProperty::FontWeight(FontWeight::BOLD));
        }
        if font.italic {
            builder.push_default(StyleProperty::FontStyle(FontStyle::Italic));
        }
        let mut layout = builder.build(text);
        let width = width.map(|width| width as f32);
        layout.break_all_lines(width);
        let (width, height) = (layout.width().into(), layout.height().into());

        let mut runs = Vec::new();
        let mut ink: Option<Area> = None;
        for line in layout.lines() {
            let metrics = line.metrics();
            let y = metrics.baseline;
            let mut x = metrics.offset;
            for run in line.runs() {
                let size = run.font_size();
                let data = run.font();
                let Some(font) = self.embed(&run) else {
                    x += run.advance();
                    continue;
                };
                let bounds = FontRef::from_index(data.data.data(), data.index)
                    .ok()
                    .map(|font| {
                        let coordinates: Vec<_> = run
                            .normalized_coords()
                            .iter()
                            .map(|c| NormalizedCoord::from_bits(c.to_bits()))
                            .collect();
                        let size = Size::new(size);
                        let metrics = font.glyph_metrics(size, coordinates.as_slice());
                        let glyphs = run.visual_clusters().flat_map(|c| c.glyphs());
                        let bounds = glyphs.map(|glyph| metrics.bounds(glyph.id.into()));
                        bounds.collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let mut bounds = bounds.into_iter();
                let start = Point::from_xy(x, y);
                let mut glyphs: Vec<KrillaGlyph> = Vec::new();
                for cluster in run.visual_clusters() {
                    let range = cluster.text_range();
                    if cluster.is_ligature_continuation() {
                        // The first letter has the glyph of all of them.
                        if let Some(glyph) = glyphs.last_mut() {
                            glyph.text_range.start = glyph.text_range.start.min(range.start);
                            glyph.text_range.end = glyph.text_range.end.max(range.end);
                        }
                        continue;
                    }
                    for glyph in cluster.glyphs() {
                        if let Some(Some(bounds)) = bounds.next()
                            && bounds.x_max > bounds.x_min
                            && bounds.y_max > bounds.y_min
                        {
                            let (x, y) = (x + glyph.x, y - glyph.y);
                            let area = Area {
                                left: f64::from(x + bounds.x_min),
                                right: f64::from(x + bounds.x_max),
                                top: f64::from(y - bounds.y_max),
                                bottom: f64::from(y - bounds.y_min),
                            };
                            ink = Some(ink.map_or(area, |ink| ink.with(&area)));
                        }
                        glyphs.push(KrillaGlyph::new(
                            GlyphId::new(glyph.id),
                            glyph.advance / size,
                            glyph.x / size,
                            glyph.y / size,
                            0.0,
                            range.clone(),
                            None,
                        ));
                        x += glyph.advance;
                    }
                }
                runs.push(Run {
                    font,
                    size,
                    start,
                    glyphs,
                });
            }
        }
        Block {
            text: text.to_owned(),
            runs,
            width,
            height,
            ink,
        }
    }

    /// Font of a run, in the form that goes in the PDF file.
    fn embed(&mut self, run: &parley::layout::Run<'_, ()>) -> Option<krilla::text::Font> {
        let data = run.font();
        let key = (data.data.id(), data.index);
        let font = self.embedded.entry(key).or_insert_with(|| {
            let variations: Vec<_> = run
                .synthesis()
                .variation_settings()
                .map(|(tag, value)| (Tag::new(&tag.to_bytes()), value))
                .collect();
            let bytes: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(data.data.clone());
            krilla::text::Font::new_variable(bytes.into(), data.index, &variations)
        });
        font.clone()
    }
}

/// The names that all the systems understand, in AMC, are not those of fonts.
fn family(name: &str) -> FontFamilyName<'_> {
    let generic = match name.to_lowercase().as_str() {
        "sans" | "sans-serif" => GenericFamily::SansSerif,
        "serif" => GenericFamily::Serif,
        "monospace" => GenericFamily::Monospace,
        _ => return FontFamilyName::Named(Cow::Borrowed(name)),
    };
    FontFamilyName::Generic(generic)
}

impl Block {
    /// Draws the text with the origin of its first line at a position.
    pub fn draw(&self, surface: &mut Surface, x: f64, y: f64, color: Color) {
        surface.push_transform(&Transform::from_translate(x as f32, y as f32));
        surface.set_stroke(None);
        surface.set_fill(Some(fill(color, 1.0)));
        for run in &self.runs {
            surface.draw_glyphs(
                run.start,
                &run.glyphs,
                run.font.clone(),
                &self.text,
                run.size,
                false,
            );
        }
        surface.pop();
    }
}

pub fn fill(color: Color, opacity: f32) -> Fill {
    Fill {
        paint: paint(color),
        opacity: NormalizedF32::new(opacity).unwrap_or(NormalizedF32::ONE),
        rule: Default::default(),
    }
}

pub fn paint(color: Color) -> krilla::paint::Paint {
    krilla::color::rgb::Color::new(color.red, color.green, color.blue).into()
}
