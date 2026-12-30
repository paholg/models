//! Where things are.

use std::ops::Mul;

use glam::{DAffine3, DQuat, DVec2, DVec3};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A move and a turn, never a mirror: a mirrored part is a piece of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement(DAffine3);

/// As twelve numbers: the matrix's columns, and then the move.
impl Serialize for Placement {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        self.0.to_cols_array().serialize(to)
    }
}

impl<'de> Deserialize<'de> for Placement {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let numbers = <[f64; 12]>::deserialize(from)?;
        Ok(Self(DAffine3::from_cols_array(&numbers)))
    }
}

impl Placement {
    pub const IDENTITY: Self = Self(DAffine3::IDENTITY);

    pub fn moved(by: DVec3) -> Self {
        Self(DAffine3::from_translation(by))
    }

    /// About an axis through the origin, counter-clockwise looking down it.
    pub fn turned(axis: DVec3, degrees: f64) -> Self {
        Self(DAffine3::from_quat(DQuat::from_axis_angle(
            axis.normalize(),
            degrees.to_radians(),
        )))
    }

    pub fn of(&self, point: DVec3) -> DVec3 {
        self.0.transform_point3(point)
    }

    /// A direction, turned as this turns things, and not moved.
    pub fn turns(&self, direction: DVec3) -> DVec3 {
        self.0.transform_vector3(direction)
    }

    pub fn as_affine(&self) -> DAffine3 {
        self.0
    }
}

impl Default for Placement {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// `a * b` places by `b`, then by `a`.
impl Mul for Placement {
    type Output = Self;

    fn mul(self, then: Self) -> Self {
        Self(self.0 * then.0)
    }
}

/// A plane to draw on: where a profile's (0, 0) is, and which ways its x and
/// its y run. A profile on it is extruded along `x × y`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    pub origin: DVec3,
    pub x: DVec3,
    pub y: DVec3,
}

impl Plane {
    pub const XY: Self = Self {
        origin: DVec3::ZERO,
        x: DVec3::X,
        y: DVec3::Y,
    };

    pub fn normal(&self) -> DVec3 {
        self.x.cross(self.y)
    }

    /// A point of a profile on it, in space.
    pub fn at(&self, point: DVec2) -> DVec3 {
        self.origin + point.x * self.x + point.y * self.y
    }
}
