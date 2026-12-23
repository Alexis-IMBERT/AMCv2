use std::ops::{Add, Mul, Sub};

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

impl Add for Point {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Point {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

impl Mul<f64> for Point {
    type Output = Self;
    fn mul(self, factor: f64) -> Self {
        Self::new(self.x * factor, self.y * factor)
    }
}

/// Top left, top right, bottom right and bottom left corners.
pub(crate) type Corners = [Point; 4];

/// Rectangle of the subject.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Area {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

impl Area {
    pub fn corners(&self) -> Corners {
        [
            Point::new(self.left, self.top),
            Point::new(self.right, self.top),
            Point::new(self.right, self.bottom),
            Point::new(self.left, self.bottom),
        ]
    }

    /// Rectangle with the same center and a size multiplied by `proportion`.
    pub fn scaled(&self, proportion: f64) -> Self {
        let margin = (1.0 - proportion) / 2.0;
        let dx = (self.right - self.left) * margin;
        let dy = (self.bottom - self.top) * margin;
        Self {
            left: self.left + dx,
            right: self.right - dx,
            top: self.top + dy,
            bottom: self.bottom - dy,
        }
    }
}

/// Position of a page on a scan: `x' = a x + b y + e`, `y' = c x + d y + f`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Transform {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Transform {
    pub(crate) fn apply(&self, p: Point) -> Point {
        Point::new(
            self.a * p.x + self.b * p.y + self.e,
            self.c * p.x + self.d * p.y + self.f,
        )
    }

    /// `None` if the transform is not invertible.
    pub(crate) fn inverse(&self) -> Option<Self> {
        let Self { a, b, c, d, e, f } = *self;
        let delta = a * d - b * c;
        (delta != 0.0 && delta.is_finite()).then(|| Self {
            a: d / delta,
            b: -b / delta,
            c: -c / delta,
            d: a / delta,
            e: (b * f - e * d) / delta,
            f: (e * c - a * f) / delta,
        })
    }

    /// Same page on the same scan turned upside down.
    pub(crate) fn rotated180(&self, width: usize, height: usize) -> Self {
        Self {
            a: -self.a,
            b: -self.b,
            c: -self.c,
            d: -self.d,
            e: width as f64 - 1.0 - self.e,
            f: height as f64 - 1.0 - self.f,
        }
    }

    /// How far the transform is from a rotation with a change of scale.
    fn distortion(&self) -> f64 {
        let Self { a, b, c, d, .. } = *self;
        ((c + b).powi(2) + (d - a).powi(2)) / (a * a + b * b)
    }

    /// Transform with the smallest square error from `from` to `to`.
    fn fit(from: &[Point], to: &[Point]) -> Option<Self> {
        let n = from.len() as f64;
        let mean =
            |points: &[Point]| points.iter().fold(Point::default(), |s, p| s + *p) * n.recip();
        let (center, target) = (mean(from), mean(to));
        let sum = |term: &dyn Fn(Point, Point) -> f64| -> f64 {
            from.iter()
                .zip(to)
                .map(|(p, q)| term(*p - center, *q - target))
                .sum()
        };
        let xx = sum(&|p, _| p.x * p.x);
        let xy = sum(&|p, _| p.x * p.y);
        let yy = sum(&|p, _| p.y * p.y);
        let delta = xx * yy - xy * xy;
        if delta == 0.0 {
            return None;
        }
        let solve = |x: f64, y: f64| ((yy * x - xy * y) / delta, (xx * y - xy * x) / delta);
        let (a, b) = solve(sum(&|p, q| p.x * q.x), sum(&|p, q| p.y * q.x));
        let (c, d) = solve(sum(&|p, q| p.x * q.y), sum(&|p, q| p.y * q.y));
        Some(Self {
            a,
            b,
            c,
            d,
            e: target.x - (a * center.x + b * center.y),
            f: target.y - (c * center.x + d * center.y),
        })
    }
}

/// Transform of the four corner marks, with the error AMC computes for it.
pub(crate) fn fit_marks(from: &Corners, to: &Corners) -> Option<(Transform, f64)> {
    let transform = Transform::fit(from, to)?;
    let error: f64 = from
        .iter()
        .zip(to)
        .map(|(p, q)| {
            let gap = *q - transform.apply(*p);
            gap.x * gap.x + gap.y * gap.y
        })
        .sum();
    Some((transform, (error / 3.0).sqrt()))
}

/// Transform of three of the four corner marks, without the one that gives the
/// most distorted page.
pub(crate) fn fit_three_marks(from: &Corners, to: &Corners) -> Option<Transform> {
    let without = |points: &Corners, omitted: usize| -> Vec<Point> {
        let kept = points.iter().enumerate().filter(|(i, _)| *i != omitted);
        kept.map(|(_, point)| *point).collect()
    };
    (0..4)
        .filter_map(|omitted| Transform::fit(&without(from, omitted), &without(to, omitted)))
        .filter(|transform| transform.distortion().is_finite())
        .min_by(|a, b| a.distortion().total_cmp(&b.distortion()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: Area = Area {
        left: 100.0,
        right: 2100.0,
        top: 150.0,
        bottom: 3000.0,
    };
    const TILTED: Transform = Transform {
        a: 0.5,
        b: 0.01,
        c: -0.01,
        d: 0.5,
        e: 12.0,
        f: -7.0,
    };

    fn assert_close(a: &Transform, b: &Transform) {
        for corner in PAGE.corners() {
            let gap = a.apply(corner) - b.apply(corner);
            assert!(gap.x.abs() < 1e-6 && gap.y.abs() < 1e-6, "{a:?} {b:?}");
        }
    }

    #[test]
    fn finds_the_transform_of_the_marks() {
        let from = PAGE.corners();
        let mut to = from.map(|p| TILTED.apply(p));
        let (transform, error) = fit_marks(&from, &to).unwrap();
        assert_close(&transform, &TILTED);
        assert!(error < 1e-6);
        // A wrong mark is left out.
        to[2].x -= 300.0;
        assert_close(&fit_three_marks(&from, &to).unwrap(), &TILTED);
        assert!(fit_marks(&from, &to).unwrap().1 > 50.0);
    }

    #[test]
    fn has_no_transform_for_marks_in_line() {
        let line = [0.0, 1.0, 2.0, 3.0].map(|x| Point::new(x, x));
        assert_eq!(fit_marks(&line, &PAGE.corners()), None);
        assert_eq!(fit_three_marks(&line, &PAGE.corners()), None);
    }

    #[test]
    fn inverts_and_rotates() {
        let inverse = TILTED.inverse().unwrap();
        for corner in PAGE.corners() {
            let gap = inverse.apply(TILTED.apply(corner)) - corner;
            assert!(gap.x.abs() < 1e-9 && gap.y.abs() < 1e-9);
        }
        let rotated = TILTED.rotated180(1000, 1500);
        let corner = rotated.apply(Point::new(0.0, 0.0));
        assert_eq!(corner, Point::new(999.0 - 12.0, 1499.0 + 7.0));
    }
}
