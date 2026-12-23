use crate::bitmap::Bitmap;

/// Smallest rectangle around an outline, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Dark area, or light area surrounded by a dark one.
#[derive(Debug)]
struct Component {
    /// Itself, or an older component that it is part of.
    parent: usize,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    /// Dark run just before the first pixel of a light area.
    before: usize,
}

/// Horizontal sequence of pixels of the same color.
#[derive(Debug, Clone, Copy)]
struct Run {
    start: i32,
    /// First pixel after the run.
    end: i32,
    component: usize,
}

#[derive(Debug, Default)]
struct Components(Vec<Component>);

impl Components {
    fn root(&mut self, mut index: usize) -> usize {
        while self.0[index].parent != index {
            let parent = self.0[index].parent;
            self.0[index].parent = self.0[parent].parent;
            index = parent;
        }
        index
    }

    /// The oldest component absorbs the other one, so that the root is the
    /// component with the first pixel in reading order.
    fn merge(&mut self, a: usize, b: usize) -> usize {
        let (a, b) = (self.root(a), self.root(b));
        let (old, new) = (a.min(b), a.max(b));
        if old != new {
            let Component {
                left,
                top,
                right,
                bottom,
                ..
            } = self.0[new];
            self.0[new].parent = old;
            let old = &mut self.0[old];
            old.left = old.left.min(left);
            old.top = old.top.min(top);
            old.right = old.right.max(right);
            old.bottom = old.bottom.max(bottom);
        }
        old
    }

    /// Adds a run touching the runs of the previous row that overlap it.
    /// `reach` is 1 if areas can touch by a corner, else 0.
    fn add(
        &mut self,
        (start, end): (i32, i32),
        y: i32,
        previous: &[Run],
        reach: i32,
        before: usize,
    ) -> Run {
        let new = self.0.len();
        self.0.push(Component {
            parent: new,
            left: start,
            top: y,
            right: end - 1,
            bottom: y,
            before,
        });
        let mut component = new;
        let first = previous.partition_point(|run| run.end + reach <= start);
        for run in &previous[first..] {
            if run.start >= end + reach {
                break;
            }
            component = self.merge(component, run.component);
        }
        if component != new && new + 1 == self.0.len() {
            // Nothing refers to the new component yet.
            self.0.pop();
        }
        Run {
            start,
            end,
            component,
        }
    }
}

/// Limits of the dark runs of a row.
fn dark_runs(row: &[u64], width: i32) -> Vec<(i32, i32)> {
    let mut runs = Vec::new();
    let mut start = None;
    for (i, &word) in row.iter().enumerate() {
        let base = i as i32 * 64;
        // Bits that differ from the previous pixel.
        let carry = u64::from(start.is_some());
        let mut changes = word ^ (word << 1 | carry);
        while changes != 0 {
            let x = base + changes.trailing_zeros() as i32;
            changes &= changes - 1;
            match start.take() {
                None => start = Some(x),
                Some(start) => runs.push((start, x)),
            }
        }
    }
    if let Some(start) = start {
        runs.push((start, width));
    }
    runs
}

/// Outlines of all dark areas and of their holes. The outline of a hole is made
/// of the dark pixels around it.
///
/// The order is the one of OpenCV, because AMC keeps the first mark found if
/// two of them are equally close to a corner: areas from the last one to the
/// first one, each followed by its holes.
pub(crate) fn outlines(image: &Bitmap) -> Vec<Bounds> {
    let (width, height) = (image.width() as i32, image.height() as i32);
    let mut dark = Components::default();
    let mut light = Components::default();
    let mut dark_above: Vec<Run> = Vec::new();
    let mut light_above: Vec<Run> = Vec::new();
    for y in 0..height {
        let mut dark_row = Vec::with_capacity(dark_above.len());
        let mut light_row = Vec::with_capacity(light_above.len());
        let mut light_start = 0;
        let mut before = usize::MAX;
        for (start, end) in dark_runs(image.row(y as usize), width) {
            if start > light_start {
                light_row.push(light.add((light_start, start), y, &light_above, 0, before));
            }
            let run = dark.add((start, end), y, &dark_above, 1, usize::MAX);
            before = run.component;
            dark_row.push(run);
            light_start = end;
        }
        if light_start < width {
            light_row.push(light.add((light_start, width), y, &light_above, 0, before));
        }
        dark_above = dark_row;
        light_above = light_row;
    }

    let mut holes: Vec<Vec<Bounds>> = Vec::new();
    holes.resize_with(dark.0.len(), Vec::new);
    for i in (0..light.0.len()).rev() {
        let hole = &light.0[i];
        let inside =
            hole.left > 0 && hole.top > 0 && hole.right < width - 1 && hole.bottom < height - 1;
        if hole.parent == i && inside {
            let bounds = Bounds {
                x: hole.left - 1,
                y: hole.top - 1,
                width: hole.right - hole.left + 3,
                height: hole.bottom - hole.top + 3,
            };
            holes[dark.root(hole.before)].push(bounds);
        }
    }
    let mut result = Vec::new();
    for (i, area) in dark.0.iter().enumerate().rev() {
        if area.parent == i {
            result.push(Bounds {
                x: area.left,
                y: area.top,
                width: area.right - area.left + 1,
                height: area.bottom - area.top + 1,
            });
            result.append(&mut holes[i]);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use image::{GrayImage, Luma};

    use super::*;

    /// Same image and same result as with OpenCV 4.6.
    #[test]
    fn finds_areas_and_holes_in_the_order_of_opencv() {
        let mut image = GrayImage::from_pixel(20, 14, Luma([255]));
        let mut fill = |x: std::ops::Range<u32>, y: std::ops::Range<u32>, value| {
            for y in y {
                for x in x.clone() {
                    image.put_pixel(x, y, Luma([value]));
                }
            }
        };
        fill(1..4, 1..4, 0);
        fill(2..3, 2..3, 255);
        fill(8..11, 1..4, 0);
        fill(9..10, 2..3, 255);
        fill(2..12, 6..12, 0);
        fill(3..5, 7..9, 255);
        fill(7..11, 7..11, 255);
        fill(8..9, 8..9, 0);
        fill(0..1, 0..1, 0);
        // The blur would erase these details: the bitmap is built from an
        // enlarged image, then read back at the original scale.
        let large = image::imageops::resize(&image, 80, 56, image::imageops::FilterType::Nearest);
        let found: Vec<_> = outlines(&Bitmap::from_gray(&large, 0.6))
            .into_iter()
            .map(|b| (b.x, b.y, b.width, b.height))
            .collect();
        let areas = found.len();
        assert_eq!(areas, 8);
        assert_eq!(found[0], (32, 32, 4, 4));
        assert_eq!(found[1], (8, 24, 40, 24));
        // Holes, with the dark pixel around them.
        assert_eq!(found[2], (27, 27, 18, 18));
        assert_eq!(found[3], (11, 27, 10, 10));
        assert_eq!(found[4], (32, 4, 12, 12));
        assert_eq!(found[5], (35, 7, 6, 6));
        assert_eq!(found[6], (0, 0, 16, 16));
        assert_eq!(found[7], (7, 7, 6, 6));
    }
}
