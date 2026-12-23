use std::{
    fs::File,
    io::{BufWriter, Cursor, Write},
    path::Path,
};

use image::{
    DynamicImage, GrayImage, ImageDecoder, ImageFormat, ImageReader, RgbImage,
    metadata::Orientation,
};
use tiff::encoder::{Compression, DeflateLevel, TiffEncoder, colortype};

use crate::{Error, Result, Settings, bitmap::Bitmap, tiff_file};

/// Reads the first image of a file, in the direction it must be seen.
pub(crate) fn open(path: &Path) -> std::result::Result<DynamicImage, String> {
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

fn decode_usual(file: &[u8]) -> image::ImageResult<DynamicImage> {
    let mut decoder = ImageReader::new(Cursor::new(file))
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    Ok(image)
}

/// Dark pixels of a scan.
pub(crate) fn ink(image: &DynamicImage, settings: &Settings) -> Bitmap {
    let threshold = |gray: &GrayImage| Bitmap::from_gray(gray, settings.dark_threshold);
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
