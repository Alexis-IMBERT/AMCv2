use std::{
    fs::File,
    io::{BufWriter, Cursor, Write},
    path::Path,
};

use image::{
    DynamicImage, GrayImage, ImageDecoder, ImageError, ImageFormat, ImageReader, RgbImage,
    error::{LimitError, LimitErrorKind},
    metadata::Orientation,
};
use tiff::encoder::{Compression, DeflateLevel, TiffEncoder, colortype};
use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::JpegDecoder;

use crate::{Error, Result, Settings, bitmap::Bitmap, tiff_file};

/// Reads the first image of a file, in the direction it must be seen.
pub fn open(path: &Path) -> std::result::Result<DynamicImage, String> {
    decode(&std::fs::read(path).map_err(|error| error.to_string())?)
}

pub(crate) fn decode(file: &[u8]) -> std::result::Result<DynamicImage, String> {
    match tiff_file::decode(file) {
        Some(image) => image,
        None => decode_usual(file).map_err(|error| error.to_string()),
    }
}

/// Width and height of the image that `decode` returns.
pub(crate) fn size(file: &[u8]) -> std::result::Result<(u32, u32), String> {
    let size = || {
        let mut decoder = ImageReader::new(Cursor::new(file))
            .with_guessed_format()?
            .into_decoder()?;
        let (width, height) = decoder.dimensions();
        Ok(match decoder.orientation()? {
            Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH => (height, width),
            _ => (width, height),
        })
    };
    match tiff_file::size(file) {
        Some(size) => Ok(size),
        None => size().map_err(|error: image::ImageError| error.to_string()),
    }
}

/// Largest width or height of an image. A page of a few pixels by millions would
/// take a very long time to read.
pub(crate) const MAX_SIDE: u32 = 1 << 16;

fn decode_usual(file: &[u8]) -> image::ImageResult<DynamicImage> {
    let mut decoder = ImageReader::new(Cursor::new(file))
        .with_guessed_format()?
        .into_decoder()?;
    let (width, height) = decoder.dimensions();
    if width.max(height) > MAX_SIDE {
        let error = LimitError::from_kind(LimitErrorKind::DimensionError);
        return Err(ImageError::Limits(error));
    }
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    Ok(image)
}

/// A scan to measure.
pub(crate) struct Scan {
    pub image: DynamicImage,
    /// Gray levels of a color JPEG or PNG file, as OpenCV reads them: it has
    /// other ways to compute them for the other formats.
    gray: Option<GrayImage>,
}

pub(crate) fn read(path: &Path) -> std::result::Result<Scan, String> {
    let file = std::fs::read(path).map_err(|error| error.to_string())?;
    let image = decode(&file)?;
    let gray = if !image.color().has_color() {
        None
    } else if file.starts_with(PNG) {
        Some(png_gray(&image.to_rgb8(), png_gamma(&file)))
    } else {
        // Two decoders may not understand a damaged file in the same way.
        let size = (image.width(), image.height());
        luminance(&file).filter(|gray| gray.dimensions() == size)
    };
    Ok(Scan { image, gray })
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Gamma of a PNG file, if it has one.
fn png_gamma(file: &[u8]) -> Option<f64> {
    let mut rest = file.get(PNG.len()..)?;
    let mut gamma = None;
    loop {
        let (length, after) = rest.split_first_chunk::<4>()?;
        let (kind, after) = after.split_first_chunk::<4>()?;
        let length = usize::try_from(u32::from_be_bytes(*length)).ok()?;
        match kind {
            b"sRGB" => return Some(0.45455),
            b"gAMA" => {
                let value = u32::from_be_bytes(*after.first_chunk::<4>()?);
                gamma = Some(f64::from(value) / 100_000.0).filter(|gamma| *gamma > 0.0);
            }
            b"IDAT" | b"IEND" => return gamma,
            _ => {}
        }
        // The checksum follows the data.
        rest = after.get(length.checked_add(4)?..)?;
    }
}

/// Gray levels computed as libpng does, with the weights that OpenCV gives it.
fn png_gray(color: &RgbImage, gamma: Option<f64>) -> GrayImage {
    let weigh = |[r, g, b]: [u8; 3], round: u32| {
        let sum = 9797 * u32::from(r) + 19234 * u32::from(g) + 3737 * u32::from(b);
        ((sum + round) >> 15) as u8
    };
    // The gamma does not count if it is close to 1.
    let tables = gamma
        .filter(|gamma| (gamma - 1.0).abs() > 0.05)
        .map(|gamma| {
            let table = |power: f64| -> Vec<u8> {
                let value = |i: u8| (255.0 * (f64::from(i) / 255.0).powf(power) + 0.5) as u8;
                (0..=255).map(value).collect()
            };
            (table(1.0 / gamma), table(gamma))
        });
    let gray = |pixel: [u8; 3]| match &tables {
        _ if pixel[0] == pixel[1] && pixel[1] == pixel[2] => pixel[0],
        Some((linear, back)) => {
            let linear = pixel.map(|value| linear[usize::from(value)]);
            back[usize::from(weigh(linear, 1 << 14))]
        }
        None => weigh(pixel, 0),
    };
    let pixels = color.pixels().map(|pixel| gray(pixel.0)).collect();
    GrayImage::from_raw(color.width(), color.height(), pixels).unwrap_or_default()
}

/// Gray levels that a color JPEG file contains. Those of its pixels are a
/// little different, because their colors were rounded.
fn luminance(file: &[u8]) -> Option<GrayImage> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::Luma);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(file), options);
    decoder.decode_headers().ok()?;
    if decoder.input_colorspace() != Some(ColorSpace::YCbCr) {
        return None;
    }
    let pixels = decoder.decode().ok()?;
    let (width, height) = decoder.dimensions()?;
    let (width, height) = (width.try_into().ok()?, height.try_into().ok()?);
    let mut image = DynamicImage::from(GrayImage::from_raw(width, height, pixels)?);
    let usual = ImageReader::new(Cursor::new(file)).with_guessed_format();
    let mut usual = usual.ok()?.into_decoder().ok()?;
    image.apply_orientation(usual.orientation().ok()?);
    Some(image.into_luma8())
}

/// Dark pixels of a scan.
pub(crate) fn ink(scan: &Scan, settings: &Settings) -> Bitmap {
    let threshold = |gray: &GrayImage| Bitmap::from_gray(gray, settings.dark_threshold);
    if let (Some(gray), false) = (&scan.gray, settings.ignore_red) {
        return threshold(gray);
    }
    let image = &scan.image;
    match image {
        DynamicImage::ImageLuma8(gray) => threshold(gray),
        DynamicImage::ImageRgb8(color) => threshold(&to_gray(color, settings.ignore_red)),
        _ if image.color().has_color() => {
            threshold(&to_gray(&image.to_rgb8(), settings.ignore_red))
        }
        _ => threshold(&image.to_luma8()),
    }
}

fn to_gray(color: &RgbImage, only_red: bool) -> GrayImage {
    let pixels = color.as_raw().chunks_exact(3);
    let gray = if only_red {
        pixels.map(|p| p[0]).collect()
    } else {
        // Usual weights, with the integers of OpenCV.
        pixels
            .map(|p| {
                let [r, g, b] = [p[0], p[1], p[2]].map(u32::from);
                ((4899 * r + 9617 * g + 1868 * b + 8192) >> 14) as u8
            })
            .collect()
    };
    GrayImage::from_raw(color.width(), color.height(), gray).unwrap_or_default()
}

/// Replaces a scan with the same one turned upside down.
pub(crate) fn rotate_file(path: &Path) -> Result<()> {
    let failed = |source: Box<dyn std::error::Error + Send + Sync>| Error::Write {
        path: path.to_owned(),
        source,
    };
    let image = open(path).map_err(|e| failed(e.into()))?.rotate180();
    let format = ImageReader::open(path)
        .and_then(|reader| reader.with_guessed_format())
        .map_err(|e| failed(e.into()))?
        .format()
        .unwrap_or(ImageFormat::Png);
    // The original is only replaced by a complete file.
    let temporary = path.with_added_extension("amcv2-tmp");
    let written = write(&image, format, &temporary)
        .and_then(|()| std::fs::rename(&temporary, path).map_err(Into::into));
    written.map_err(|e| {
        // What matters is the first error.
        let _ = std::fs::remove_file(&temporary);
        failed(e)
    })
}

pub(crate) fn write(
    image: &DynamicImage,
    format: ImageFormat,
    path: &Path,
) -> std::result::Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut file = BufWriter::new(File::create(path)?);
    match format {
        ImageFormat::Tiff => {
            let mut encoder = TiffEncoder::new(&mut file)?
                .with_compression(Compression::Deflate(DeflateLevel::Balanced));
            let (width, height) = (image.width(), image.height());
            if image.color().has_color() {
                encoder.write_image::<colortype::RGB8>(width, height, &image.to_rgb8())?;
            } else {
                encoder.write_image::<colortype::Gray8>(width, height, &image.to_luma8())?;
            }
        }
        ImageFormat::Jpeg => write_jpeg(&mut file, image, 95)?,
        _ => image.write_to(&mut file, format)?,
    }
    file.flush()?;
    file.get_ref().sync_all()?;
    Ok(())
}

pub(crate) fn write_jpeg(
    writer: impl Write,
    image: &DynamicImage,
    quality: u8,
) -> image::ImageResult<()> {
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(writer, quality);
    if image.color().has_color() {
        image.to_rgb8().write_with_encoder(encoder)
    } else {
        image.to_luma8().write_with_encoder(encoder)
    }
}

#[cfg(test)]
mod tests {
    use image::Rgb;

    use super::*;

    #[test]
    fn reads_the_gray_levels_of_a_color_jpeg_as_opencv() {
        let scan = include_bytes!("../tests/fixtures/color.jpg");
        let expected = include_bytes!("../tests/fixtures/color-gray.png");
        let expected = decode(expected).unwrap().into_luma8();
        assert_eq!(luminance(scan), Some(expected));
        // Without this, some pixels are different.
        let color = decode(scan).unwrap().into_rgb8();
        assert_ne!(luminance(scan), Some(to_gray(&color, false)));
        assert_eq!(luminance(b"another file"), None);
    }

    #[test]
    fn reads_the_gray_levels_of_a_color_png_as_opencv() {
        for (name, gamma) in [
            ("plain", None),
            ("gamma", Some(0.6)),
            ("srgb", Some(0.45455)),
        ] {
            let fixture = |name: &str| {
                let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/png");
                std::path::PathBuf::from(format!("{folder}/{name}.png"))
            };
            let scan = fixture(name);
            assert_eq!(png_gamma(&std::fs::read(&scan).unwrap()), gamma);
            let expected = open(&fixture(&format!("{name}-gray"))).unwrap();
            let gray = read(&scan).unwrap().gray.unwrap();
            assert!(gray == expected.into_luma8(), "{name}");
        }
        for length in 0..PNG.len() + 20 {
            assert_eq!(png_gamma(&[PNG, &[255; 20]].concat()[..length]), None);
        }
    }

    #[test]
    fn rotates_files_in_place() {
        let directory = tempfile::tempdir().unwrap();
        let mut image = RgbImage::from_pixel(32, 16, Rgb([255; 3]));
        for y in 0..8 {
            for x in 0..8 {
                image.put_pixel(x, y, Rgb([200, 0, 0]));
            }
        }
        for (name, tolerance) in [("a.png", 0), ("a.tif", 0), ("a.jpg", 25), ("a.ppm", 0)] {
            let path = directory.path().join(name);
            image.save(&path).unwrap();
            rotate_file(&path).unwrap();
            let rotated = open(&path).unwrap().to_rgb8();
            for (x, y, pixel) in image.enumerate_pixels() {
                for (a, b) in pixel.0.iter().zip(rotated[(31 - x, 15 - y)].0) {
                    assert!(a.abs_diff(b) <= tolerance, "{name} {x} {y}");
                }
            }
        }
        // No temporary file is left.
        assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 4);
    }
}
