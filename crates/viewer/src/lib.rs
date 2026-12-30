//! A view of a design's pieces, to look at closely: to take apart, cut
//! through and measure.
//!
//! [`Viewer`] holds all that is seen and how, and changes with what a person
//! does. It draws nothing, so that it can be tested without a screen.
//! [`Renderer`] draws it, with WebGL.

mod camera;
mod geometry;
mod pick;
mod render;
mod view;

pub use camera::Camera;
pub use geometry::{Edge, EdgeKind, Pick, PickKind, Row, mm};
pub use render::Renderer;
pub use view::{Look, Piece, Section, Shape, Tool, Viewer};

/// The direction the pieces are seen from at first.
pub const ISO: glam::DVec3 = glam::DVec3::new(-1.0, -1.4, 1.1);
