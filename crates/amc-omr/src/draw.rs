use image::{Rgb, RgbImage};

use crate::{components::Bounds, geometry::Corners};

pub(crate) const BLUE: Rgb<u8> = Rgb([38, 69, 223]);
pub(crate) const PINK: Rgb<u8> = Rgb([223, 38, 203]);
pub(crate) const GREEN: Rgb<u8> = Rgb([60, 198, 127]);
pub(crate) const RED: Rgb<u8> = Rgb([193, 29, 27]);

/// Draws a closed line through four points.
pub(crate) fn outline(image: &mut RgbImage, corners: &Corners, color: Rgb<u8>) {
    let points = corners.map(|p| (p.x as i64, p.y as i64));
    for (i, from) in points.iter().enumerate() {
        line(image, *from, points[(i + 1) % 4], color);
    }
}

pub(crate) fn rectangle(image: &mut RgbImage, bounds: &Bounds, color: Rgb<u8>) {
    let [x, y, w, h] = [bounds.x, bounds.y, bounds.width, bounds.height].map(i64::from);
    let points = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    for (i, from) in points.iter().enumerate() {
        line(image, *from, points[(i + 1) % 4], color);
    }
}

/// Bresenham's algorithm.
fn line(image: &mut RgbImage, (mut x, mut y): (i64, i64), (x1, y1): (i64, i64), color: Rgb<u8>) {
    // A far away point comes from a wrong transform: it is not worth drawing.
    const FAR: i64 = 1 << 20;
    if [x, y, x1, y1].iter().any(|v| v.abs() > FAR) {
        return;
    }
    let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
    let (step_x, step_y) = ((x1 - x).signum(), (y1 - y).signum());
    let mut error = dx + dy;
    loop {
        if let (Ok(px), Ok(py)) = (u32::try_from(x), u32::try_from(y))
            && let Some(pixel) = image.get_pixel_mut_checked(px, py)
        {
            *pixel = color;
        }
        if (x, y) == (x1, y1) {
            return;
        }
        let twice = 2 * error;
        if twice >= dy {
            error += dy;
            x += step_x;
        }
        if twice <= dx {
            error += dx;
            y += step_y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Point;

    #[test]
    fn draws_outlines_that_leave_the_image() {
        let mut image = RgbImage::new(10, 10);
        let corners = [(-5.0, 2.0), (7.0, 2.0), (7.0, 20.0), (-5.0, 20.0)];
        outline(&mut image, &corners.map(|(x, y)| Point::new(x, y)), RED);
        let drawn = |x, y| image[(x, y)] == RED;
        assert!((0..8).all(|x| drawn(x, 2)));
        assert!((2..10).all(|y| drawn(7, y)));
        assert_eq!(image.pixels().filter(|p| **p == RED).count(), 15);
    }
}
