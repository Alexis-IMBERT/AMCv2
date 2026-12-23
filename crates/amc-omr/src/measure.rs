use crate::{
    bitmap::Bitmap,
    geometry::{Area, Corners, Transform},
    layout::Shape,
};

/// Number of pixels in a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Darkness {
    pub total: u32,
    pub black: u32,
}

impl Darkness {
    pub fn ratio(self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            f64::from(self.black) / f64::from(self.total)
        }
    }
}

/// Position of a page on a scan, both ways.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placement {
    pub to_scan: Transform,
    to_subject: Transform,
}

impl Placement {
    pub fn new(to_scan: Transform) -> Option<Self> {
        Some(Self {
            to_scan,
            to_subject: to_scan.inverse()?,
        })
    }

    pub fn corners(&self, area: &Area) -> Corners {
        area.corners().map(|corner| self.to_scan.apply(corner))
    }

    /// Counts the pixels of the scan inside a box of the subject.
    pub fn measure(&self, scan: &Bitmap, area: &Area, shape: Shape) -> Darkness {
        let mut darkness = Darkness::default();
        if scan.width() == 0 || scan.height() == 0 {
            return darkness;
        }
        let corners = self.corners(area);
        let range = |values: [f64; 4], size: usize| {
            let last = (size - 1) as f64;
            let min = values.into_iter().fold(f64::INFINITY, f64::min);
            let max = values.into_iter().fold(f64::NEG_INFINITY, f64::max);
            min.clamp(0.0, last) as usize..=max.clamp(0.0, last) as usize
        };
        let columns = range(corners.map(|p| p.x), scan.width());
        let inside = Inside::new(area, shape);
        let Transform { a, b, c, d, e, f } = self.to_subject;
        for y in range(corners.map(|p| p.y), scan.height()) {
            for x in columns.clone() {
                let (px, py) = (x as f64, y as f64);
                if inside.contains(a * px + b * py + e, c * px + d * py + f) {
                    darkness.total += 1;
                    darkness.black += u32::from(scan.get(x, y));
                }
            }
        }
        darkness
    }
}

/// Points at most at a distance `radius` from a rectangle, inside `limits`.
struct Inside {
    limits: Area,
    /// Rectangle, reduced to a segment for an oval.
    core: Area,
    radius: f64,
}

impl Inside {
    fn new(area: &Area, shape: Shape) -> Self {
        let mut core = *area;
        let mut radius = 0.0;
        if shape == Shape::Oval {
            // An oval is a rectangle between two half discs.
            radius = (area.right - area.left).min(area.bottom - area.top) / 2.0;
            core.left += radius;
            core.right -= radius;
            core.top += radius;
            core.bottom -= radius;
        }
        Self {
            limits: *area,
            core,
            radius,
        }
    }

    fn contains(&self, x: f64, y: f64) -> bool {
        let within = |x: f64, y: f64, area: &Area| {
            x >= area.left && x <= area.right && y >= area.top && y <= area.bottom
        };
        if self.radius == 0.0 {
            return within(x, y, &self.limits);
        }
        let dx = (self.core.left - x).max(x - self.core.right).max(0.0);
        let dy = (self.core.top - y).max(y - self.core.bottom).max(0.0);
        dx * dx + dy * dy <= self.radius * self.radius
    }
}

#[cfg(test)]
mod tests {
    use image::{GrayImage, Luma};

    use super::*;

    const IDENTITY: Transform = Transform {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    };

    fn count(area: Area, shape: Shape) -> Darkness {
        // The left half is dark.
        let image = GrayImage::from_fn(100, 80, |x, _| Luma([if x < 50 { 0 } else { 255 }]));
        let ink = Bitmap::from_gray(&image, 0.6);
        Placement::new(IDENTITY)
            .unwrap()
            .measure(&ink, &area, shape)
    }

    #[test]
    fn counts_the_pixels_of_a_box() {
        let area = Area {
            left: 40.0,
            right: 59.0,
            top: 10.0,
            bottom: 19.0,
        };
        let darkness = count(area, Shape::Rectangle);
        assert_eq!((darkness.total, darkness.black), (200, 100));
        assert_eq!(darkness.ratio(), 0.5);
    }

    #[test]
    fn an_oval_has_round_ends() {
        for (width, height) in [(60.0, 20.0), (20.0, 60.0), (30.0, 30.0)] {
            let area = Area {
                left: 10.2,
                right: 10.2 + width,
                top: 5.3,
                bottom: 5.3 + height,
            };
            let short = f64::min(width, height);
            let expected =
                std::f64::consts::PI * short * short / 4.0 + (width - height).abs() * short;
            let total = f64::from(count(area, Shape::Oval).total);
            assert!(
                (total - expected).abs() < 0.03 * expected,
                "{total} {expected}"
            );
        }
    }

    #[test]
    fn a_box_outside_the_scan_is_not_dark() {
        let area = Area {
            left: 200.0,
            right: 220.0,
            top: 10.0,
            bottom: 20.0,
        };
        assert_eq!(count(area, Shape::Rectangle).ratio(), 0.0);
    }
}
