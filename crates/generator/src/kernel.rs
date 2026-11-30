//! What `generator` asks of a B-rep kernel. It depends on none: a front-end
//! hands it one, `kernel-brepkit`'s say.
//!
//! One kernel holds one design's solids, each by an id that only it can
//! read. Projects don't call it: they use [`crate::Solid`], which does.

use glam::DVec3;

use crate::{Placed, Placement};

/// A solid in the kernel that made it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SolidId(pub u64);

/// An edge of one solid: of no use once that solid is cut, fused or eased
/// into another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EdgeId(pub u64);

/// The kernel couldn't, or made something that isn't a solid.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{doing}: {why}")]
pub struct Failed {
    /// What was asked of it: `chamfer`.
    pub doing: &'static str,
    pub why: String,
}

/// Why a kernel fails that leaves nothing: shapes that share nothing have
/// nothing in common.
pub const NOTHING: &str = "nothing is left";

impl Failed {
    /// Whether for want of anything left.
    pub fn left_nothing(&self) -> bool {
        self.why == NOTHING
    }
}

/// An edge, as a project picks edges by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub id: EdgeId,
    pub kind: EdgeKind,
    pub ends: [DVec3; 2],
    /// Halfway along it.
    pub middle: DVec3,
    /// Which way it runs there: of length one.
    pub along: DVec3,
    pub length: f64,
    /// Whether its faces meet in a ridge, not a valley; none where they meet
    /// smoothly.
    pub convex: Option<bool>,
    /// How far its faces' normals turn across it, there, in degrees: 90 at
    /// a box's edge, 45 at a chamfer's.
    pub turn: f64,
}

/// Where a point is, of a solid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Inside,
    Outside,
    /// On its surface.
    On,
}

/// A face, as an audit looks faces over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    pub area: f64,
    /// Among its corners.
    pub at: DVec3,
    /// The corners of the box round its own.
    pub bounds: [DVec3; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    Line,
    Arc,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Measure {
    pub volume: f64,
    /// Its bounding box's corners.
    pub bounds: [DVec3; 2],
}

/// Triangles, three indices each, counter-clockwise from outside.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub points: Vec<DVec3>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    /// What its triangles enclose.
    pub fn volume(&self) -> f64 {
        let corner = |i: u32| self.points[i as usize];
        let six: f64 = self
            .triangles
            .iter()
            .map(|&[a, b, c]| corner(a).dot(corner(b).cross(corner(c))))
            .sum();
        six / 6.0
    }

    /// Its lowest corner and its highest: both the origin, of none.
    pub fn bounds(&self) -> [DVec3; 2] {
        let first = self.points.first().copied().unwrap_or_default();
        self.points
            .iter()
            .fold([first; 2], |[lo, hi], &p| [lo.min(p), hi.max(p)])
    }
}

/// A B-rep kernel. Each operation leaves the solids it's given as they were,
/// and returns a new one that is valid and exact, or fails: one that would
/// hand back an approximation says so instead. So does one that would leave
/// nothing: there is no empty solid.
///
/// What it may take as given, of what it's handed:
///
/// * an outline is closed, its last segment ending where it starts; it
///   doesn't cross itself, and a region's holes are inside its outline and
///   apart from each other;
/// * a plane's `x` and `y` are of length 1, and square to each other;
/// * a solid's or an edge's id is one this kernel made, and an edge's is of
///   the solid it's given with.
///
/// It fails what isn't so where it can tell, but needn't look.
pub trait Kernel {
    /// A profile, extruded `depth` along its plane's normal, or against it
    /// if `depth` is negative. Whichever way its outlines turn.
    fn extrude(&mut self, profile: &Placed, depth: f64) -> Result<SolidId, Failed>;

    /// Through outlines of lines and arcs, alike in how many sides each has
    /// and which are arcs, joined side to side: lines by flat faces, arcs by
    /// ruled ones.
    fn loft(&mut self, sections: &[Placed]) -> Result<SolidId, Failed>;

    /// Smoothly through sections, each all in one and with as many corners
    /// as the rest, from the first to the last: and on to `apex`, where it
    /// closes to a point. Smooth from section to section, not round each.
    fn skin(&mut self, sections: &[Placed], apex: Option<DVec3>) -> Result<SolidId, Failed>;

    /// A solid of flat triangles, each three of the points, counter-
    /// clockwise seen from outside it: which close, and don't cross.
    fn facets(&mut self, points: &[DVec3], triangles: &[[u32; 3]]) -> Result<SolidId, Failed>;

    /// A solid `by` times its size, more than nothing, about a point.
    fn scaled(&mut self, solid: SolidId, by: f64, about: DVec3) -> Result<SolidId, Failed>;

    /// A profile all in one, turned about the axis through `origin` along
    /// `along` by this many degrees, to a turn: counter-clockwise, seen from
    /// the axis's tip. None of it is across the axis.
    fn revolve(
        &mut self,
        profile: &Placed,
        origin: DVec3,
        along: DVec3,
        degrees: f64,
    ) -> Result<SolidId, Failed>;

    /// One solid of several, which must come to one piece. Of one, a copy.
    fn fuse(&mut self, solids: &[SolidId]) -> Result<SolidId, Failed>;

    /// The first, less the rest, all at once: far quicker than one by one.
    fn cut(&mut self, solid: SolidId, tools: &[SolidId]) -> Result<SolidId, Failed>;

    /// What two share.
    fn common(&mut self, a: SolidId, b: SolidId) -> Result<SolidId, Failed>;

    fn chamfer(
        &mut self,
        solid: SolidId,
        edges: &[EdgeId],
        distance: f64,
    ) -> Result<SolidId, Failed>;

    fn fillet(&mut self, solid: SolidId, edges: &[EdgeId], radius: f64) -> Result<SolidId, Failed>;

    /// A copy, placed.
    fn placed(&mut self, solid: SolidId, by: &Placement) -> Result<SolidId, Failed>;

    fn edges(&self, solid: SolidId) -> Result<Vec<Edge>, Failed>;

    fn faces(&self, solid: SolidId) -> Result<Vec<Face>, Failed>;

    fn measure(&self, solid: SolidId) -> Result<Measure, Failed>;

    /// Where each of these points is of a solid: on it, if within
    /// `tolerance` of its surface. Many at once, as a kernel may have to
    /// ready the solid to be asked.
    fn sides(&self, solid: SolidId, points: &[DVec3], tolerance: f64) -> Result<Vec<Side>, Failed>;

    /// How far apart two solids are at their nearest, and where: a point of
    /// each. Nothing, for two that touch or overlap.
    fn apart(&self, a: SolidId, b: SolidId) -> Result<(f64, [DVec3; 2]), Failed>;

    /// The corners of the box round a solid, alone: its volume may be slow
    /// to take.
    fn bounds(&self, solid: SolidId) -> Result<[DVec3; 2], Failed> {
        Ok(self.measure(solid)?.bounds)
    }

    /// Closed, and within `tolerance` of the solid.
    fn mesh(&self, solid: SolidId, tolerance: f64) -> Result<Mesh, Failed>;

    /// A STEP file of these solids, each as it is: they needn't touch.
    fn step(&self, solids: &[SolidId]) -> Result<Vec<u8>, Failed>;

    /// A solid exactly, to the last bit, as only a kernel of this kind
    /// need read: for `load`, in another of them.
    fn dump(&self, solid: SolidId) -> Result<Vec<u8>, Failed>;

    /// What a kernel of this kind dumped, in this one.
    fn load(&mut self, dump: &[u8]) -> Result<SolidId, Failed>;
}
