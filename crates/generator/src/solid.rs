//! What projects draw with: solids that know their kernel.

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use glam::{DVec2, DVec3};

use crate::{
    Edge, Face, Failed, Kernel, Measure, Mesh, Placed, Placement, Plane, Profile, SolidId,
};

type Shared = Rc<RefCell<dyn Kernel>>;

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
    pub fn new(kernel: impl Kernel + 'static) -> Self {
        Self {
            kernel: Rc::new(RefCell::new(kernel)),
        }
    }

    fn solid(&self, id: SolidId) -> Solid {
        Solid {
            id,
            kernel: self.kernel.clone(),
        }
    }

    /// A profile, extruded `depth` along its plane's normal.
    pub fn extrude(&self, profile: &Placed, depth: f64) -> Result<Solid, Failed> {
        let id = self.kernel.borrow_mut().extrude(profile, depth)?;
        Ok(self.solid(id))
    }

    /// Through outlines of as many points each, joined point to point by flat
    /// faces.
    pub fn loft(&self, sections: &[Placed]) -> Result<Solid, Failed> {
        let id = self.kernel.borrow_mut().loft(sections)?;
        Ok(self.solid(id))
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

    /// One solid of several.
    pub fn fuse(&self, solids: &[Solid]) -> Result<Solid, Failed> {
        let ids: Vec<SolidId> = solids.iter().map(|s| s.id).collect();
        let id = self.kernel.borrow_mut().fuse(&ids)?;
        Ok(self.solid(id))
    }
}

impl Draw {
    /// Triangles within `tolerance` of a solid.
    pub(crate) fn mesh(&self, solid: &Solid, tolerance: f64) -> Result<Mesh, Failed> {
        self.kernel.borrow().mesh(solid.id, tolerance)
    }

    /// A STEP file of these.
    pub(crate) fn step(&self, solids: &[Solid]) -> Result<Vec<u8>, Failed> {
        let ids: Vec<SolidId> = solids.iter().map(|s| s.id).collect();
        self.kernel.borrow().step(&ids)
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
        let id = self.kernel.borrow_mut().cut(self.id, &tools)?;
        Ok(self.made(id))
    }

    pub fn fuse(&self, other: &Solid) -> Result<Solid, Failed> {
        let id = self.kernel.borrow_mut().fuse(&[self.id, other.id])?;
        Ok(self.made(id))
    }

    /// What the two share.
    pub fn common(&self, other: &Solid) -> Result<Solid, Failed> {
        let id = self.kernel.borrow_mut().common(self.id, other.id)?;
        Ok(self.made(id))
    }

    pub fn edges(&self) -> Result<Vec<Edge>, Failed> {
        self.kernel.borrow().edges(self.id)
    }

    pub fn faces(&self) -> Result<Vec<Face>, Failed> {
        self.kernel.borrow().faces(self.id)
    }

    /// The edges `pick` takes, chamfered.
    pub fn chamfer(&self, distance: f64, pick: impl Fn(&Edge) -> bool) -> Result<Solid, Failed> {
        let edges: Vec<_> = self
            .edges()?
            .iter()
            .filter(|e| pick(e))
            .map(|e| e.id)
            .collect();
        let id = self
            .kernel
            .borrow_mut()
            .chamfer(self.id, &edges, distance)?;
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
        let id = self.kernel.borrow_mut().fillet(self.id, &edges, radius)?;
        Ok(self.made(id))
    }

    /// A copy, placed.
    pub fn placed(&self, by: &Placement) -> Result<Solid, Failed> {
        let id = self.kernel.borrow_mut().placed(self.id, by)?;
        Ok(self.made(id))
    }

    /// Triangles within `tolerance` of it: for showing it, or where its exact
    /// measure is slow to take.
    pub fn mesh(&self, tolerance: f64) -> Result<Mesh, Failed> {
        self.kernel.borrow().mesh(self.id, tolerance)
    }

    pub fn measure(&self) -> Result<Measure, Failed> {
        self.kernel.borrow().measure(self.id)
    }
}
