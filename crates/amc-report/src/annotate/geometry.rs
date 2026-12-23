//! Positions on the subject, on a scan and on the paper.

use super::plan::{Paper, Side};

/// Rectangle of the subject.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

impl Area {
    pub fn center(&self) -> (f64, f64) {
        (
            (self.left + self.right) / 2.0,
            (self.top + self.bottom) / 2.0,
        )
    }

    /// Smallest area that contains both.
    pub fn with(&self, other: &Self) -> Self {
        Self {
            left: self.left.min(other.left),
            right: self.right.max(other.right),
            top: self.top.min(other.top),
            bottom: self.bottom.max(other.bottom),
        }
    }

    pub fn width(&self) -> f64 {
        self.right - self.left
    }

    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }
}

/// `x' = a x + b y + e`, `y' = c x + d y + f`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

impl Matrix {
    /// `None` if the page would be reduced to a line.
    pub fn new([a, b, c, d, e, f]: [f64; 6]) -> Option<Self> {
        let matrix = Self { a, b, c, d, e, f };
        let determinant = matrix.determinant();
        (determinant != 0.0 && determinant.is_finite() && (e + f).is_finite()).then_some(matrix)
    }

    pub fn scale(x: f64, y: f64) -> Self {
        Self {
            a: x,
            b: 0.0,
            c: 0.0,
            d: y,
            e: 0.0,
            f: 0.0,
        }
    }

    /// The same, followed by a change of scale.
    pub fn scaled(self, factor: f64) -> Self {
        Self {
            a: self.a * factor,
            b: self.b * factor,
            c: self.c * factor,
            d: self.d * factor,
            e: self.e * factor,
            f: self.f * factor,
        }
    }

    /// Image of a point.
    pub fn apply(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (
            self.a * x + self.b * y + self.e,
            self.c * x + self.d * y + self.f,
        )
    }

    /// Point with a given image.
    pub fn invert(&self, (x, y): (f64, f64)) -> (f64, f64) {
        let (x, y) = (x - self.e, y - self.f);
        let determinant = self.determinant();
        (
            (self.d * x - self.b * y) / determinant,
            (self.a * y - self.c * x) / determinant,
        )
    }

    fn determinant(&self) -> f64 {
        self.a * self.d - self.b * self.c
    }

    /// Length that becomes 1.
    pub fn unit(&self) -> f64 {
        // Image of the diagonal of a square by the inverse of the matrix.
        let Self { a, b, c, d, .. } = *self;
        let determinant = self.determinant();
        let (x, y) = ((d - b) / determinant, (a - c) / determinant);
        ((x * x + y * y) / 2.0).sqrt()
    }

    /// Horizontal position of a side of the paper on the subject, `margin`
    /// points inside the paper if the subject goes further.
    pub fn margin(&self, side: Side, y: f64, paper: &Paper, margin: f64) -> f64 {
        let width = paper.width / paper.density * 72.0;
        let x = match side {
            Side::Left => 0.0,
            Side::Right => paper.width,
        };
        let position = self.a * x + self.b * y + self.e;
        let inside = position.clamp(margin.min(width / 2.0), (width - margin).max(width / 2.0));
        if self.a == 0.0 || inside == position {
            x
        } else {
            (inside - self.b * y - self.e) / self.a
        }
    }

    pub fn to_krilla(self) -> krilla::geom::Transform {
        let [a, b, c, d, e, f] =
            [self.a, self.b, self.c, self.d, self.e, self.f].map(|value| value as f32);
        krilla::geom::Transform::from_row(a, c, b, d, e, f)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_texts_on_the_paper() {
        let paper = Paper {
            width: 2480.0,
            height: 3508.0,
            density: 300.0,
        };
        let inside = |matrix: &Matrix, side| matrix.margin(side, 1000.0, &paper, 10.0);
        let points = Matrix::scale(0.24, 0.24);
        assert!((points.unit() - 1.0 / 0.24).abs() < 1e-9);
        assert!((inside(&points, Side::Left) - 10.0 / 0.24).abs() < 1e-9);
        assert!((inside(&points, Side::Right) - (2480.0 - 10.0 / 0.24)).abs() < 1e-9);
        // The scan is smaller than the paper: the margin is far enough.
        let small = Matrix::new([0.2, 0.0, 0.0, 0.2, 50.0, 20.0]).unwrap();
        assert_eq!(inside(&small, Side::Left), 0.0);
        assert_eq!(inside(&small, Side::Right), 2480.0);
        // The scan is turned.
        let turned = Matrix::new([0.24, 0.01, -0.01, 0.24, -20.0, 0.0]).unwrap();
        let x = inside(&turned, Side::Left);
        assert!((0.24 * x + 0.01 * 1000.0 - 20.0 - 10.0).abs() < 1e-9);
        assert_eq!(Matrix::new([0.0; 6]), None);
        let (x, y) = turned.invert(turned.apply((300.0, 500.0)));
        assert!((x - 300.0).abs() < 1e-9 && (y - 500.0).abs() < 1e-9);
    }
}
