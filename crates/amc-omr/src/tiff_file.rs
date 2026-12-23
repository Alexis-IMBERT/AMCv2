//! TIFF images that the `image` crate cannot read: faxes, which are what most
//! copiers make, and images with a palette.

use std::{collections::HashMap, io::Cursor};

use fax::{
    BitReader, Color,
    maps::{Mode, black, mode, white},
    slice_reader,
};
use image::{DynamicImage, GrayImage, RgbImage};
use tiff::decoder::{Decoder, DecodingResult};

use crate::scan::MAX_SIDE;

const SUBFILE_TYPE: u16 = 254;
const WIDTH: u16 = 256;
const HEIGHT: u16 = 257;
const BITS_PER_SAMPLE: u16 = 258;
const COMPRESSION: u16 = 259;
const PHOTOMETRIC: u16 = 262;
const FILL_ORDER: u16 = 266;
const STRIP_OFFSETS: u16 = 273;
const ROWS_PER_STRIP: u16 = 278;
const STRIP_BYTE_COUNTS: u16 = 279;
const T4_OPTIONS: u16 = 292;
const COLOR_MAP: u16 = 320;

/// Bit of `SUBFILE_TYPE` for a small version of another image.
const REDUCED: u32 = 1;

/// Values of `PHOTOMETRIC`.
const BLACK_IS_ZERO: u32 = 1;
const PALETTE: u32 = 3;

/// Decodes the first image of a file. Returns `None` if another decoder must be
/// used.
pub(crate) fn decode(file: &[u8]) -> Option<Result<DynamicImage, String>> {
    let directory = Directory::first(file)?;
    let coding = match directory.number(COMPRESSION) {
        Some(2) => Coding::ModifiedHuffman,
        Some(3) => Coding::Group3 {
            mixed: directory.number(T4_OPTIONS).unwrap_or(0) & 1 == 1,
        },
        Some(4) => Coding::Group4,
        _ if directory.number(PHOTOMETRIC) == Some(PALETTE) => {
            return Some(read_palette(file, &directory));
        }
        _ => return None,
    };
    let image = read_fax(file, &directory, coding);
    Some(image.ok_or_else(|| "the fax data is damaged".into()))
}

/// Size of the first image, if `decode` reads it.
pub(crate) fn size(file: &[u8]) -> Option<(u32, u32)> {
    let directory = Directory::first(file)?;
    let own = matches!(directory.number(COMPRESSION), Some(2..=4))
        || directory.number(PHOTOMETRIC) == Some(PALETTE);
    own.then(|| Some((directory.number(WIDTH)?, directory.number(HEIGHT)?)))?
}

/// Positions of the images that are pages. Empty if the file is not a TIFF
/// image, or not a usual one.
pub(crate) fn pages(file: &[u8]) -> Vec<u32> {
    let mut all = Vec::new();
    let mut pages = Vec::new();
    let mut next = Directory::start(file);
    while let Some(position) = next.filter(|p| *p != 0 && !all.contains(p)) {
        let Some(directory) = Directory::read(file, position) else {
            break;
        };
        all.push(position);
        if directory.number(SUBFILE_TYPE).unwrap_or(0) & REDUCED == 0 {
            pages.push(position);
        }
        next = directory.next;
    }
    if pages.is_empty() { all } else { pages }
}

/// Same file, but starting with another page.
pub(crate) fn page(file: &[u8], position: u32) -> Vec<u8> {
    let mut file = file.to_vec();
    let position = if file.starts_with(b"II") {
        position.to_le_bytes()
    } else {
        position.to_be_bytes()
    };
    if let Some(start) = file.get_mut(4..8) {
        start.copy_from_slice(&position);
    }
    file
}

fn integer(file: &[u8], position: usize, size: usize) -> Option<u32> {
    let bytes = file.get(position..position.checked_add(size)?)?.iter();
    let join = |value: u32, byte: &u8| value << 8 | u32::from(*byte);
    Some(if file.starts_with(b"II") {
        bytes.rev().fold(0, join)
    } else {
        bytes.fold(0, join)
    })
}

/// Description of an image.
struct Directory {
    /// Values of the tags that are integers.
    tags: HashMap<u16, Vec<u32>>,
    little_endian: bool,
    /// Position in the file of the value of `PHOTOMETRIC`.
    photometric: usize,
    /// Position of the next image, or 0.
    next: Option<u32>,
}

impl Directory {
    fn first(file: &[u8]) -> Option<Self> {
        Self::read(file, Self::start(file)?)
    }

    /// Position of the first image of a TIFF file.
    fn start(file: &[u8]) -> Option<u32> {
        matches!(file.get(..4)?, b"II*\0" | b"MM\0*").then(|| integer(file, 4, 4))?
    }

    fn read(file: &[u8], start: u32) -> Option<Self> {
        let integer = |position, size| integer(file, position, size);
        let start = start as usize;
        let mut tags = HashMap::new();
        let mut photometric = 0;
        let count = integer(start, 2)? as usize;
        for i in 0..count {
            let entry = start.checked_add(2 + 12 * i)?;
            let tag = integer(entry, 2)? as u16;
            let size = match integer(entry + 2, 2)? {
                1 => 1,
                3 => 2,
                4 => 4,
                _ => continue,
            };
            let count = integer(entry + 4, 4)? as usize;
            let position = if count.checked_mul(size)? <= 4 {
                entry + 8
            } else {
                integer(entry + 8, 4)? as usize
            };
            if tag == PHOTOMETRIC {
                photometric = position;
            }
            // A wrong count stops at the end of the file.
            let values = (0..count).map_while(|i| integer(position.checked_add(i * size)?, size));
            tags.insert(tag, values.collect());
        }
        Some(Self {
            tags,
            little_endian: file.starts_with(b"II"),
            photometric,
            next: integer(start.checked_add(2 + 12 * count)?, 4),
        })
    }

    fn numbers(&self, tag: u16) -> &[u32] {
        self.tags.get(&tag).map_or(&[], Vec::as_slice)
    }

    fn number(&self, tag: u16) -> Option<u32> {
        self.numbers(tag).first().copied()
    }
}

/// Decodes the numbers of the colors as gray levels, then replaces them.
fn read_palette(file: &[u8], directory: &Directory) -> Result<DynamicImage, String> {
    let bits = directory.number(BITS_PER_SAMPLE).unwrap_or(1);
    if !matches!(bits, 1 | 2 | 4 | 8) {
        return Err(format!("palettes of {bits} bits are not supported"));
    }
    let colors = 1 << bits;
    let map = directory.numbers(COLOR_MAP);
    if map.len() != 3 * colors {
        return Err("the palette is incomplete".into());
    }
    let mut gray = file.to_vec();
    let value = if directory.little_endian {
        [BLACK_IS_ZERO as u8, 0]
    } else {
        [0, BLACK_IS_ZERO as u8]
    };
    gray[directory.photometric..][..2].copy_from_slice(&value);
    let error = |e: tiff::TiffError| e.to_string();
    let mut decoder = Decoder::new(Cursor::new(gray)).map_err(error)?;
    let (width, height) = decoder.dimensions().map_err(error)?;
    if width.max(height) > MAX_SIDE {
        return Err("the image is too large".into());
    }
    let DecodingResult::U8(data) = decoder.read_image().map_err(error)? else {
        return Err("unexpected type of pixels".into());
    };
    let per_byte = 8 / bits as usize;
    let mut pixels = Vec::with_capacity(3 * width as usize * height as usize);
    for row in data.chunks((width as usize).div_ceil(per_byte).max(1)) {
        for x in 0..width as usize {
            let byte = row.get(x / per_byte).copied().unwrap_or(0);
            let shift = 8 - bits as usize * (x % per_byte + 1);
            let color = usize::from(byte >> shift) & (colors - 1);
            // Red values are stored first, then green, then blue.
            pixels.extend((0..3).map(|i| (map[color + i * colors] * 255 / 65535) as u8));
        }
    }
    RgbImage::from_raw(width, height, pixels)
        .map(DynamicImage::ImageRgb8)
        .ok_or_else(|| "the image is truncated".into())
}

/// Codings of ITU-T recommendations T.4 and T.6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coding {
    /// Lengths of runs, each row starting on a new byte.
    ModifiedHuffman,
    /// Same, with a mark at the end of rows. If `mixed`, some rows are described
    /// by their differences with the previous one.
    Group3 { mixed: bool },
    /// All rows are described by their differences.
    Group4,
}

fn read_fax(file: &[u8], directory: &Directory, coding: Coding) -> Option<DynamicImage> {
    /// Protects the memory from a wrong size.
    const MAX_PIXELS: u64 = 1 << 29;

    let width = directory.number(WIDTH)?;
    let height = directory.number(HEIGHT)?;
    if u64::from(width) * u64::from(height) > MAX_PIXELS || width.max(height) > MAX_SIDE {
        return None;
    }
    // A white pixel is coded as 0.
    let (light, dark) = match directory.number(PHOTOMETRIC) {
        Some(BLACK_IS_ZERO) => (0, 255),
        _ => (255, 0),
    };
    let rows = directory.number(ROWS_PER_STRIP).unwrap_or(height).max(1);
    let offsets = directory.numbers(STRIP_OFFSETS);
    let sizes = directory.numbers(STRIP_BYTE_COUNTS);
    let mut pixels = Vec::new();
    for (i, first) in (0..height).step_by(rows as usize).enumerate() {
        let start = *offsets.get(i)? as usize;
        let end = match sizes.get(i) {
            Some(size) => start.checked_add(*size as usize)?.min(file.len()),
            None => file.len(),
        };
        let mut data = file.get(start..end)?.to_vec();
        if directory.number(FILL_ORDER) == Some(2) {
            for byte in &mut data {
                *byte = byte.reverse_bits();
            }
        }
        for changes in decode_rows(data, coding, width, rows.min(height - first))? {
            let mut color = light;
            let mut x = 0;
            for change in changes.into_iter().chain([width]) {
                pixels.extend(std::iter::repeat_n(color, (change - x) as usize));
                color = light + dark - color;
                x = change;
            }
        }
    }
    GrayImage::from_raw(width, height, pixels).map(DynamicImage::ImageLuma8)
}

/// Increasing positions where the color of a row changes. It starts white.
type Changes = Vec<u32>;

fn decode_rows(mut data: Vec<u8>, coding: Coding, width: u32, count: u32) -> Option<Vec<Changes>> {
    // The reader needs bits after the last code.
    data.extend([0; 4]);
    let mut reader = slice_reader(&data);
    let mut rows: Vec<Changes> = Vec::new();
    while rows.len() < count as usize {
        let previous = rows.last().map_or(&[][..], Vec::as_slice);
        let row = match coding {
            Coding::Group4 => Some(differences(&mut reader, previous, width)?),
            Coding::ModifiedHuffman => {
                let row = runs(&mut reader, width);
                let padding = reader.bits_to_byte_boundary();
                reader.consume(padding).ok()?;
                row
            }
            Coding::Group3 { mixed } => {
                let mut by_runs = true;
                while skip_end_of_row(&mut reader)? {
                    if mixed {
                        by_runs = reader.peek(1)? == 1;
                        reader.consume(1).ok()?;
                    }
                }
                let row = if by_runs {
                    runs(&mut reader, width)
                } else {
                    differences(&mut reader, previous, width)
                };
                if row.is_none() {
                    // Transmission error: goes to the next row.
                    while reader.peek(11)? != 0 {
                        reader.consume(1).ok()?;
                    }
                }
                row
            }
        };
        // A damaged row is replaced by the previous one.
        let row = row.unwrap_or_else(|| previous.to_vec());
        rows.push(row);
    }
    Some(rows)
}

/// Skips a mark, made of at least 11 zeros and a one. Returns whether there is
/// one, or `None` at the end of the data.
fn skip_end_of_row(reader: &mut impl BitReader) -> Option<bool> {
    if reader.peek(11)? != 0 {
        return Some(false);
    }
    while reader.peek(1)? == 0 {
        reader.consume(1).ok()?;
    }
    reader.consume(1).ok()?;
    Some(true)
}

fn push(changes: &mut Changes, position: u32, width: u32) {
    if changes.last() == Some(&position) {
        // Two changes at the same place cancel each other.
        changes.pop();
    } else if position < width {
        changes.push(position);
    }
}

/// Length of a run: the sum of codes until one is lower than 64.
fn run(reader: &mut impl BitReader, color: Color) -> Option<u32> {
    let mut length = 0u32;
    loop {
        let part = match color {
            Color::White => white::decode(reader),
            Color::Black => black::decode(reader),
        }?;
        length = length.checked_add(part.into())?;
        if part < 64 {
            return Some(length);
        }
    }
}

/// Decodes a row given by the lengths of its runs.
fn runs(reader: &mut impl BitReader, width: u32) -> Option<Changes> {
    let mut changes = Changes::new();
    let mut position = 0u32;
    let mut color = Color::White;
    while position < width {
        position = position.checked_add(run(reader, color)?)?;
        push(&mut changes, position, width);
        color = !color;
    }
    (position == width).then_some(changes)
}

/// Decodes a row given by its differences with the previous one.
fn differences(reader: &mut impl BitReader, previous: &[u32], width: u32) -> Option<Changes> {
    let mut changes = Changes::new();
    // `None` before the first pixel.
    let mut position: Option<u32> = None;
    let mut color = Color::White;
    while position.is_none_or(|position| position < width) {
        // Next change of the previous row towards the other color.
        let next = (usize::from(color == Color::Black)..previous.len())
            .step_by(2)
            .find(|i| position.is_none_or(|position| previous[*i] > position));
        let change = |i: usize| next.and_then(|n| previous.get(n + i)).unwrap_or(&width);
        let start = position.unwrap_or(0);
        let end = match mode::decode(reader)? {
            Mode::Pass => *change(1),
            Mode::Vertical(delta) => {
                let end = change(0).checked_add_signed(delta.into())?;
                push(&mut changes, end, width);
                color = !color;
                end
            }
            Mode::Horizontal => {
                let middle = start.checked_add(run(reader, color)?)?;
                push(&mut changes, middle, width);
                let end = middle.checked_add(run(reader, !color)?)?;
                push(&mut changes, end, width);
                end
            }
            Mode::Extension | Mode::EOF => return None,
        };
        if end < start || end > width {
            return None;
        }
        position = Some(end);
    }
    Some(changes)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn read(name: &str) -> Vec<u8> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tiff");
        std::fs::read(folder.join(name)).unwrap()
    }

    /// The files were made with libtiff.
    #[test]
    fn decodes_faxes_and_palettes() {
        for (name, reference) in [
            ("rle.tif", "fax.png"),
            ("g3.tif", "fax.png"),
            ("g3-fill.tif", "fax.png"),
            ("g3-mixed.tif", "fax.png"),
            ("g4-lsb.tif", "fax.png"),
            ("g4-strips.tif", "fax.png"),
            ("palette.tif", "palette.png"),
            ("palette-big-endian.tif", "palette.png"),
            ("palette-1.tif", "palette-1.png"),
            ("palette-2.tif", "palette-2.png"),
            ("palette-4.tif", "palette-4.png"),
        ] {
            let image = decode(&read(name)).expect(name).expect(name);
            let reference = image::load_from_memory(&read(reference)).unwrap();
            let (image, reference) = (image.to_rgb8(), reference.to_rgb8());
            assert_eq!(image.dimensions(), reference.dimensions());
            assert_eq!(size(&read(name)), Some(image.dimensions()));
            // The 16 bits of a palette are rounded.
            let same = |(a, b): (&u8, &u8)| a.abs_diff(*b) <= 1;
            assert!(image.iter().zip(reference.iter()).all(same), "{name}");
        }
    }

    #[test]
    fn leaves_other_files_to_other_decoders() {
        for file in [
            &b""[..],
            b"II*\0",
            b"II*\0\xff\xff\xff\xff",
            &read("fax.png"),
        ] {
            assert!(decode(file).is_none());
        }
    }

    #[test]
    fn rejects_damaged_faxes() {
        for name in ["rle.tif", "g3.tif", "g3-mixed.tif", "g4-lsb.tif"] {
            let file = read(name);
            for cut in 0..file.len() {
                // Truncated files, then files with a wrong byte.
                let _ = decode(&file[..cut]);
                let mut wrong = file.clone();
                wrong[cut] ^= 0x55;
                let _ = decode(&wrong);
            }
        }
        // The rows of this fax are after its description.
        let mut file = read("g4-lsb.tif");
        let start = Directory::first(&file).unwrap().numbers(STRIP_OFFSETS)[0] as usize;
        file[start..start + 60].fill(0);
        assert!(decode(&file).unwrap().is_err());
    }

    /// Such an image has few pixels, but each row takes time.
    #[test]
    fn refuses_very_long_images() {
        let mut file = read("g4-lsb.tif");
        let start = u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize;
        let entry = (start + 2..)
            .step_by(12)
            .find(|entry| file[*entry..entry + 2] == HEIGHT.to_le_bytes())
            .unwrap();
        file[entry + 2..entry + 4].copy_from_slice(&4u16.to_le_bytes());
        file[entry + 8..entry + 12].copy_from_slice(&(MAX_SIDE + 1).to_le_bytes());
        assert_eq!(size(&file).unwrap().1, MAX_SIDE + 1);
        assert!(decode(&file).unwrap().is_err());
    }
}
