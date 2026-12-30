//! Where the pieces are looked at from.

use std::f64::consts::{FRAC_PI_2, TAU};

use glam::{DMat3, DMat4, DVec2, DVec3};

/// A camera without perspective, so that lengths look alike near and far. The
/// z axis always points up in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// What is in the middle of the view.
    pub target: DVec3,
    /// The direction from there to the eye, as angles around the z axis and
    /// up from the xy plane.
    pub yaw: f64,
    pub pitch: f64,
    /// Half of how much of the world the view is high, in mm.
    pub half: f64,
}

impl Camera {
    pub fn new(target: DVec3, from: DVec3, half: f64) -> Self {
        let from = from.normalize();
        Self {
            target,
            yaw: from.y.atan2(from.x),
            pitch: from.z.clamp(-1.0, 1.0).asin(),
            half,
        }
    }

    /// The direction to the eye.
    pub fn back(&self) -> DVec3 {
        let (sin, cos) = self.yaw.sin_cos();
        let (up, out) = self.pitch.sin_cos();
        DVec3::new(cos * out, sin * out, up)
    }

    /// The view's right, its up, and the direction to the eye.
    pub fn axes(&self) -> DMat3 {
        let back = self.back();
        let right = DVec3::new(-self.yaw.sin(), self.yaw.cos(), 0.0);
        DMat3::from_cols(right, back.cross(right), back)
    }

    /// The world as the eye sees it, from `far` away.
    pub fn view(&self, far: f64) -> DMat4 {
        let turn = self.axes().transpose();
        DMat4::from_mat3_translation(turn, turn * -(self.target + self.back() * far))
    }

    pub fn projection(&self, size: DVec2, far: f64) -> DMat4 {
        let wide = self.half * size.x / size.y;
        // From the eye to twice as deep as the target, as WebGL's -1 to 1.
        DMat4::from_translation(DVec3::NEG_Z)
            * DMat4::from_scale(DVec3::new(1.0 / wide, 1.0 / self.half, -1.0 / far))
    }

    /// How many mm a pixel is.
    pub fn pixel(&self, size: DVec2) -> f64 {
        2.0 * self.half / size.y
    }

    /// The point under a pixel, in the plane through the target.
    pub fn at(&self, pixel: DVec2, size: DVec2) -> DVec3 {
        let off = (pixel - size / 2.0) * self.pixel(size);
        self.target + self.axes() * DVec3::new(off.x, -off.y, 0.0)
    }

    /// The pixel that a point is under.
    pub fn pixel_of(&self, at: DVec3, size: DVec2) -> DVec2 {
        let seen = self.axes().transpose() * (at - self.target) / self.pixel(size);
        size / 2.0 + DVec2::new(seen.x, -seen.y)
    }

    /// Goes around the target. Dragging as far as the view is high is a whole
    /// turn.
    pub fn turn(&mut self, by: DVec2, size: DVec2) {
        let by = by * TAU / size.y;
        self.yaw -= by.x;
        self.pitch = (self.pitch + by.y).clamp(-FRAC_PI_2, FRAC_PI_2);
    }

    /// Slides the world along with the pointer.
    pub fn slide(&mut self, by: DVec2, size: DVec2) {
        let by = by * self.pixel(size);
        self.target -= self.axes() * DVec3::new(by.x, -by.y, 0.0);
    }

    /// Shows this many times as much, and keeps what is under a pixel there.
    pub fn zoom(&mut self, by: f64, pixel: DVec2, size: DVec2) {
        let before = self.at(pixel, size);
        self.half = (self.half * by).clamp(1e-3, 1e5);
        self.target += before - self.at(pixel, size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ISO;

    const SIZE: DVec2 = DVec2::new(800.0, 600.0);

    #[test]
    fn a_pixel_is_over_the_point_it_shows() {
        let camera = Camera::new(DVec3::new(3.0, 4.0, 5.0), ISO, 50.0);
        let pixel = DVec2::new(123.0, 456.0);
        let at = camera.at(pixel, SIZE);
        assert!(camera.pixel_of(at, SIZE).abs_diff_eq(pixel, 1e-9));
        // The matrices agree with it.
        let seen = (camera.projection(SIZE, 100.0) * camera.view(100.0)).project_point3(at);
        let seen = DVec2::new(seen.x + 1.0, 1.0 - seen.y) * SIZE / 2.0;
        assert!(seen.abs_diff_eq(pixel, 1e-9), "{seen}");
    }

    #[test]
    fn zooming_keeps_what_is_under_the_pointer() {
        let mut camera = Camera::new(DVec3::ZERO, ISO, 50.0);
        let pixel = DVec2::new(700.0, 100.0);
        let before = camera.at(pixel, SIZE);
        camera.zoom(0.25, pixel, SIZE);
        assert!(camera.at(pixel, SIZE).abs_diff_eq(before, 1e-9));
        assert_eq!(camera.half, 12.5);
    }

    #[test]
    fn from_the_top_x_is_to_the_right() {
        let camera = Camera::new(DVec3::ZERO, DVec3::new(0.0, -1e-4, 1.0), 50.0);
        assert!(camera.axes().x_axis.abs_diff_eq(DVec3::X, 1e-9));
        assert!(camera.axes().y_axis.abs_diff_eq(DVec3::Y, 1e-3));
    }
}
