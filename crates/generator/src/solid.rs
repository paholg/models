//! What projects draw with: solids that know their kernel.

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use glam::{DVec2, DVec3};

use crate::{
    Edge, Face, Failed, Kernel, Measure, Mesh, Placed, Placement, Plane, Profile, Region, Side,
    SolidId,
};

/// A kernel, behind a lock: a solid may be drawn on one thread and read on
/// another, though one kernel does one thing at a time.
type Shared = Arc<Mutex<dyn Kernel + Send>>;

/// The kernel, to ask one thing of. Whatever panicked with it held left
/// it as it was before what it was asked.
fn held(kernel: &Shared) -> MutexGuard<'_, dyn Kernel + Send + 'static> {
    kernel.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What an object's `draw` is given, to make its solids with.
#[derive(Clone)]
pub struct Draw {
    kernel: Shared,
}

/// A solid. Every operation makes a new one, and fails where the kernel
/// does: at the line that asked.
#[derive(Clone)]
pub struct Solid {
    id: SolidId,
    kernel: Shared,
}

impl fmt::Debug for Solid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Solid({})", self.id.0)
    }
}

impl Draw {
    /// For a design: its solids all go in this one kernel.
    pub fn new(kernel: impl Kernel + Send + 'static) -> Self {
        Self {
            kernel: Arc::new(Mutex::new(kernel)),
        }
    }

    fn solid(&self, id: SolidId) -> Solid {
        Solid {
            id,
            kernel: self.kernel.clone(),
        }
    }

    /// A solid another kernel of this kind drew, from [`Solid::dump`]: the
    /// same, in this one.
    pub fn load(&self, dump: &[u8]) -> Result<Solid, Failed> {
        let id = held(&self.kernel).load(dump)?;
        Ok(self.solid(id))
    }

    /// A profile, extruded `depth` along its plane's normal.
    pub fn extrude(&self, profile: &Placed, depth: f64) -> Result<Solid, Failed> {
        let id = held(&self.kernel).extrude(profile, depth)?;
        Ok(self.solid(id))
    }

    /// Through outlines of lines and arcs, alike in how many sides each has
    /// and which are arcs, joined side to side.
    pub fn loft(&self, sections: &[Placed]) -> Result<Solid, Failed> {
        let id = held(&self.kernel).loft(sections)?;
        Ok(self.solid(id))
    }

    /// A solid of flat triangles, each three of the points, counter-
    /// clockwise seen from outside it.
    pub fn facets(&self, points: &[DVec3], triangles: &[[u32; 3]]) -> Result<Solid, Failed> {
        let id = held(&self.kernel).facets(points, triangles)?;
        Ok(self.solid(id))
    }

    /// Smoothly through sections, each all in one and with as many corners
    /// as the rest: and on to `apex`, where it closes to a point.
    pub fn skin(&self, sections: &[Placed], apex: Option<DVec3>) -> Result<Solid, Failed> {
        let id = held(&self.kernel).skin(sections, apex)?;
        Ok(self.solid(id))
    }

    /// A profile all in one, turned about the axis through `origin` along
    /// `along` by this many degrees, to a turn: counter-clockwise, seen from
    /// the axis's tip.
    pub fn revolve(
        &self,
        profile: &Placed,
        origin: DVec3,
        along: DVec3,
        degrees: f64,
    ) -> Result<Solid, Failed> {
        let id = held(&self.kernel).revolve(profile, origin, along, degrees)?;
        Ok(self.solid(id))
    }

    /// A profile in x and y, drawn up from `z0`.
    pub fn up(&self, profile: &Profile, z0: f64, height: f64) -> Result<Solid, Failed> {
        let plane = Plane {
            origin: z0 * DVec3::Z,
            ..Plane::XY
        };
        self.extrude(&profile.clone().on(plane), height)
    }

    /// A box, corner to corner.
    pub fn block(&self, lo: DVec3, hi: DVec3) -> Result<Solid, Failed> {
        let corners = [(lo.x, lo.y), (hi.x, lo.y), (hi.x, hi.y), (lo.x, hi.y)];
        self.prism(&corners.map(DVec2::from), lo.z, hi.z)
    }

    /// A polygon in x and y, wound either way, from `z0` up to `z1`.
    pub fn prism(&self, points: &[DVec2], z0: f64, z1: f64) -> Result<Solid, Failed> {
        let plane = Plane {
            origin: z0 * DVec3::Z,
            ..Plane::XY
        };
        self.extrude(&Profile::polygon_wound(points).0.on(plane), z1 - z0)
    }

    /// A profile with no holes, extruded `depth` along its plane's normal, or
    /// against it if `depth` is negative, its sides leaning in by `lean`
    /// degrees as they go: each region to itself shrunk, corner to corner.
    pub fn taper(&self, profile: &Placed, depth: f64, lean: f64) -> Result<Solid, Failed> {
        let inset = depth.abs() * lean.to_radians().tan();
        let far = Plane {
            origin: profile.plane.origin + depth * profile.plane.normal(),
            ..profile.plane
        };
        let mut solids = Vec::new();
        for region in &profile.profile.regions {
            let near = Profile {
                regions: vec![region.clone()],
            };
            let end = near.offset(-inset)?;
            let whole = self.leaned([&near, &end], [profile.plane, far], depth < 0.0);
            let Err(failed) = whole else {
                solids.extend(whole);
                continue;
            };
            // A kernel may not manage a region whose corners are all in a
            // line, as the ends of a C's two arcs are: so in two, either
            // side of its middle, which have corners there too.
            let [lo, hi] = near.bounds();
            let middle = (lo.x + hi.x) / 2.0;
            let reach = (hi - lo).max_element() + inset + 1.0;
            for side in [-1.0, 1.0] {
                let half = Profile::polygon_wound(&[
                    DVec2::new(middle, lo.y - reach),
                    DVec2::new(middle + side * reach, lo.y - reach),
                    DVec2::new(middle + side * reach, hi.y + reach),
                    DVec2::new(middle, hi.y + reach),
                ])
                .0;
                let ends = [near.intersection(&half)?, end.intersection(&half)?];
                let part = self.leaned([&ends[0], &ends[1]], [profile.plane, far], depth < 0.0);
                // Why the whole wouldn't go, if its halves won't either.
                solids.push(part.map_err(|_| failed.clone())?);
            }
        }
        match &solids[..] {
            [] => Err(Failed {
                doing: "taper",
                why: "nothing to extrude".into(),
            }),
            [one] => Ok(one.clone()),
            _ => self.fuse(&solids),
        }
    }

    /// From one region on its plane to another on its own, side to side,
    /// from the corners of each nearest each other.
    fn leaned(&self, ends: [&Profile; 2], planes: [Plane; 2], back: bool) -> Result<Solid, Failed> {
        let ([near], [far]) = (&ends[0].regions[..], &ends[1].regions[..]) else {
            return Err(Failed {
                doing: "taper",
                why: "a region leans in to nothing, or to pieces".into(),
            });
        };
        let far = Profile {
            regions: vec![Region {
                outline: far.outline.begun_near(near.outline.start),
                holes: Vec::new(),
            }],
        };
        let near = Profile {
            regions: vec![Region {
                outline: near.outline.clone(),
                holes: Vec::new(),
            }],
        };
        if back {
            self.loft(&[far.on(planes[1]), near.on(planes[0])])
        } else {
            self.loft(&[near.on(planes[0]), far.on(planes[1])])
        }
    }

    /// One solid of several.
    pub fn fuse(&self, solids: &[Solid]) -> Result<Solid, Failed> {
        let ids: Vec<SolidId> = solids.iter().map(|s| s.id).collect();
        let id = held(&self.kernel).fuse(&ids)?;
        Ok(self.solid(id))
    }
}

impl Draw {
    /// Triangles within `tolerance` of a solid.
    pub(crate) fn mesh(&self, solid: &Solid, tolerance: f64) -> Result<Mesh, Failed> {
        held(&self.kernel).mesh(solid.id, tolerance)
    }

    /// A STEP file of these.
    pub(crate) fn step(&self, solids: &[Solid]) -> Result<Vec<u8>, Failed> {
        let ids: Vec<SolidId> = solids.iter().map(|s| s.id).collect();
        held(&self.kernel).step(&ids)
    }
}

impl Solid {
    pub fn id(&self) -> SolidId {
        self.id
    }

    fn made(&self, id: SolidId) -> Solid {
        Solid {
            id,
            kernel: self.kernel.clone(),
        }
    }

    pub fn cut(&self, tool: &Solid) -> Result<Solid, Failed> {
        self.cut_all(std::slice::from_ref(tool))
    }

    /// Less all of them, at once.
    pub fn cut_all(&self, tools: &[Solid]) -> Result<Solid, Failed> {
        let tools: Vec<SolidId> = tools.iter().map(|s| s.id).collect();
        let id = held(&self.kernel).cut(self.id, &tools)?;
        Ok(self.made(id))
    }

    pub fn fuse(&self, other: &Solid) -> Result<Solid, Failed> {
        let id = held(&self.kernel).fuse(&[self.id, other.id])?;
        Ok(self.made(id))
    }

    /// What the two share.
    pub fn common(&self, other: &Solid) -> Result<Solid, Failed> {
        let id = held(&self.kernel).common(self.id, other.id)?;
        Ok(self.made(id))
    }

    pub fn edges(&self) -> Result<Vec<Edge>, Failed> {
        held(&self.kernel).edges(self.id)
    }

    pub fn faces(&self) -> Result<Vec<Face>, Failed> {
        held(&self.kernel).faces(self.id)
    }

    /// The edges `pick` takes, chamfered.
    pub fn chamfer(&self, distance: f64, pick: impl Fn(&Edge) -> bool) -> Result<Solid, Failed> {
        let edges: Vec<_> = self
            .edges()?
            .iter()
            .filter(|e| pick(e))
            .map(|e| e.id)
            .collect();
        let id = held(&self.kernel).chamfer(self.id, &edges, distance)?;
        Ok(self.made(id))
    }

    /// The edges `pick` takes, rounded.
    pub fn fillet(&self, radius: f64, pick: impl Fn(&Edge) -> bool) -> Result<Solid, Failed> {
        let edges: Vec<_> = self
            .edges()?
            .iter()
            .filter(|e| pick(e))
            .map(|e| e.id)
            .collect();
        let id = held(&self.kernel).fillet(self.id, &edges, radius)?;
        Ok(self.made(id))
    }

    /// The same, `by` times its size, about a point.
    pub fn scaled(&self, by: f64, about: DVec3) -> Result<Solid, Failed> {
        let id = held(&self.kernel).scaled(self.id, by, about)?;
        Ok(self.made(id))
    }

    /// A copy, placed.
    pub fn placed(&self, by: &Placement) -> Result<Solid, Failed> {
        let id = held(&self.kernel).placed(self.id, by)?;
        Ok(self.made(id))
    }

    /// It, exactly, for a kernel of the same kind to [`Draw::load`]: one on
    /// another thread, say.
    pub fn dump(&self) -> Result<Vec<u8>, Failed> {
        held(&self.kernel).dump(self.id)
    }

    /// Triangles within `tolerance` of it: for showing it, or where its exact
    /// measure is slow to take.
    pub fn mesh(&self, tolerance: f64) -> Result<Mesh, Failed> {
        held(&self.kernel).mesh(self.id, tolerance)
    }

    /// Where each of these points is of it: on it, if within `tolerance` of
    /// its surface.
    pub fn sides(&self, points: &[DVec3], tolerance: f64) -> Result<Vec<Side>, Failed> {
        held(&self.kernel).sides(self.id, points, tolerance)
    }

    /// How far it is from another at their nearest, and where: a point of
    /// each. Nothing, for two that touch or overlap.
    pub fn apart(&self, other: &Solid) -> Result<(f64, [DVec3; 2]), Failed> {
        held(&self.kernel).apart(self.id, other.id)
    }

    /// The corners of the box round it, without its volume, which may be
    /// slow to take.
    pub fn bounds(&self) -> Result<[DVec3; 2], Failed> {
        held(&self.kernel).bounds(self.id)
    }

    pub fn measure(&self) -> Result<Measure, Failed> {
        held(&self.kernel).measure(self.id)
    }
}
