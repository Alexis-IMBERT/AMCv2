use image::GrayImage;

/// Black and white image. A set bit is a dark pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bitmap {
    width: usize,
    height: usize,
    /// Number of words per row.
    stride: usize,
    /// The first pixel of a row is the lowest bit of its first word. The bits
    /// after the last pixel are always 0.
    words: Vec<u64>,
}

impl Bitmap {
    pub fn new(width: usize, height: usize) -> Self {
        let stride = width.div_ceil(64);
        Self {
            width,
            height,
            stride,
            words: vec![0; stride * height],
        }
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn get(&self, x: usize, y: usize) -> bool {
        self.row(y)[x / 64] >> (x % 64) & 1 == 1
    }

    pub fn row(&self, y: usize) -> &[u64] {
        &self.words[y * self.stride..][..self.stride]
    }

    /// Slightly blurs the image, then keeps the pixels darker than `threshold`
    /// times its lightest value.
    pub fn from_gray(image: &GrayImage, threshold: f64) -> Self {
        /// Gaussian kernel of standard deviation 1, scaled to a sum of 256.
        const KERNEL: [u32; 3] = [70, 116, 70];

        let (width, height) = (image.width() as usize, image.height() as usize);
        let mut result = Self::new(width, height);
        if width == 0 || height == 0 {
            return result;
        }
        let lightest = image.as_raw().iter().max().copied().unwrap_or_default();
        let level = (f64::from(lightest) * threshold).floor().clamp(-1.0, 255.0);
        // A blurred value is above the level if its rounded value is.
        let limit = ((level + 1.0) * 65536.0 - 32768.0).max(0.0) as u32;

        let blur_row = |y: usize| {
            let source = &image.as_raw()[y * width..][..width];
            let mut row = vec![0u32; width];
            let blurred = |a, b, c| {
                KERNEL[0] * u32::from(a) + KERNEL[1] * u32::from(b) + KERNEL[2] * u32::from(c)
            };
            for (value, s) in row[width.min(1)..].iter_mut().zip(source.windows(3)) {
                *value = blurred(s[0], s[1], s[2]);
            }
            // The image is mirrored around its first and last pixels.
            let last = width - 1;
            row[0] = blurred(source[1.min(last)], source[0], source[1.min(last)]);
            let next = last.saturating_sub(1);
            row[last] = blurred(source[next], source[last], source[next]);
            row
        };

        let mirrored = |y: isize| {
            let last = height as isize - 1;
            let y = y.abs();
            let y = if y > last { 2 * last - y } else { y };
            y.max(0) as usize
        };
        let mut above = blur_row(mirrored(-1));
        let mut current = blur_row(0);
        for y in 0..height {
            let below = blur_row(mirrored(y as isize + 1));
            let row = &mut result.words[y * result.stride..][..result.stride];
            for (i, word) in row.iter_mut().enumerate() {
                let range = i * 64..width.min(i * 64 + 64);
                let values = above[range.clone()]
                    .iter()
                    .zip(&current[range.clone()])
                    .zip(&below[range]);
                for (bit, ((a, b), c)) in values.enumerate() {
                    let value = KERNEL[0] * a + KERNEL[1] * b + KERNEL[2] * c;
                    *word |= u64::from(value < limit) << bit;
                }
            }
            above = std::mem::replace(&mut current, below);
        }
        result
    }

    /// Fills holes smaller than `radius`.
    pub fn close(&mut self, radius: usize) {
        self.dilate(radius);
        self.invert();
        self.dilate(radius);
        self.invert();
    }

    /// Removes spots smaller than `radius`.
    pub fn open(&mut self, radius: usize) {
        self.invert();
        self.dilate(radius);
        self.invert();
        self.dilate(radius);
    }

    fn invert(&mut self) {
        for word in &mut self.words {
            *word = !*word;
        }
        self.clear_padding();
    }

    fn clear_padding(&mut self) {
        let used = self.width % 64;
        if used != 0 {
            let mask = (1 << used) - 1;
            for row in self.words.chunks_exact_mut(self.stride) {
                row[self.stride - 1] &= mask;
            }
        }
    }

    /// Extends dark areas by a disc.
    fn dilate(&mut self, radius: usize) {
        // Half width of the disc, for each distance to its center.
        let spans: Vec<usize> = (0..=radius)
            .map(|dy| {
                let r = radius as f64;
                let d = dy as f64;
                (r * (1.0 - d * d / (r * r).max(1.0)).sqrt()).round_ties_even() as usize
            })
            .collect();
        // `widened` is the image extended horizontally by `span`.
        let mut widened = self.clone();
        let mut result = Self::new(self.width, self.height);
        for span in 0..=radius {
            if span > 0 {
                widened.widen();
            }
            for (dy, _) in spans.iter().enumerate().filter(|(_, s)| **s == span) {
                result.merge_shifted(&widened, dy);
            }
        }
        *self = result;
    }

    /// Extends dark areas by one pixel to the left and to the right.
    fn widen(&mut self) {
        if self.stride == 0 {
            return;
        }
        for row in self.words.chunks_exact_mut(self.stride) {
            let mut previous = 0;
            for i in 0..row.len() {
                let word = row[i];
                let next = row.get(i + 1).copied().unwrap_or(0);
                row[i] = word | word << 1 | previous >> 63 | word >> 1 | next << 63;
                previous = word;
            }
        }
        self.clear_padding();
    }

    /// Adds the dark pixels of `other`, moved up and down by `dy`.
    fn merge_shifted(&mut self, other: &Self, dy: usize) {
        if dy >= self.height {
            return;
        }
        let offset = dy * self.stride;
        let length = self.words.len() - offset;
        for (word, other) in self.words[offset..].iter_mut().zip(&other.words) {
            *word |= other;
        }
        if dy > 0 {
            for (word, other) in self.words[..length].iter_mut().zip(&other.words[offset..]) {
                *word |= other;
            }
        }
    }

    pub fn rotate180(&mut self) {
        self.words.reverse();
        let padding = self.stride * 64 - self.width;
        if self.stride == 0 {
            return;
        }
        for row in self.words.chunks_exact_mut(self.stride) {
            for i in 0..row.len() {
                let word = row[i].reverse_bits();
                // `reverse_bits` puts the padding first.
                let next = row.get(i + 1).map_or(0, |word| word.reverse_bits());
                row[i] = if padding == 0 {
                    word
                } else {
                    word >> padding | next << (64 - padding)
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `.` is light, everything else is dark.
    fn bitmap(rows: &[&str]) -> Bitmap {
        let mut result = Bitmap::new(rows[0].len(), rows.len());
        for (y, row) in rows.iter().enumerate() {
            for (x, _) in row.bytes().enumerate().filter(|(_, c)| *c != b'.') {
                result.words[y * result.stride + x / 64] |= 1 << (x % 64);
            }
        }
        result
    }

    #[test]
    fn fills_holes_and_removes_spots() {
        let mut image = bitmap(&[
            "..............",
            "..............",
            "..######......",
            "..######...#..",
            "..##.###......",
            "..######......",
            "..######......",
            "..............",
            "..............",
        ]);
        image.close(1);
        assert!(image.get(4, 4));
        assert!(image.get(11, 3));
        image.open(1);
        assert!(image.get(4, 4));
        assert!(!image.get(11, 3));
        // The disc of radius 1 is a cross, which does not fit in the corners.
        assert!(!image.get(2, 2));
        assert!(image.get(3, 2));
    }

    #[test]
    fn dark_areas_are_kept_at_the_edges() {
        let mut image = bitmap(&["##..", "##..", "...."]);
        image.open(1);
        assert_eq!(image, bitmap(&["##..", "#...", "...."]));
    }

    #[test]
    fn rotates() {
        for width in [5, 64, 65, 130] {
            let mut image = Bitmap::new(width, 3);
            for (x, y) in [(0, 0), (3, 1), (width - 2, 2)] {
                image.words[y * image.stride + x / 64] |= 1 << (x % 64);
            }
            let before = image.clone();
            image.rotate180();
            for y in 0..3 {
                for x in 0..width {
                    assert_eq!(
                        image.get(x, y),
                        before.get(width - 1 - x, 2 - y),
                        "{width} {x} {y}"
                    );
                }
            }
            image.rotate180();
            assert_eq!(image, before);
        }
    }

    #[test]
    fn accepts_tiny_images() {
        for (width, height) in [(0, 0), (1, 1), (2, 1), (1, 2)] {
            let image = GrayImage::from_pixel(width, height, image::Luma([9]));
            let mut bitmap = Bitmap::from_gray(&image, 0.6);
            assert_eq!(bitmap, Bitmap::new(width as usize, height as usize));
            bitmap.close(2);
            bitmap.open(2);
            bitmap.rotate180();
        }
    }
}
