//! `generator`'s kernel, by way of brepkit: the one crate here that depends on
//! it, and so on the AGPL.
//!
//! brepkit answers some hard booleans with a mesh's, and some blends with a
//! solid that isn't one, without saying so: everything it makes is checked
//! here, and what doesn't pass fails.

mod edges;
mod sketch;

use std::collections::{HashMap, HashSet};
use std::fmt::Display;

use brepkit_check::classify::{ClassifyOptions, PointClassification, SolidClassifier};
use brepkit_heal::upgrade::unify_same_domain::{UnifyOptions, unify_same_domain};
use brepkit_io::arena_io::{deserialize_solid, serialize_solid};
use brepkit_math::mat::Mat4;
use brepkit_operations::OperationsError;
use brepkit_operations::blend_ops::fillet_v2;
use brepkit_operations::boolean::{
    BooleanOp, BooleanOptions, boolean_with_options, compound_cut, mesh_fallback_count,
};
use brepkit_operations::copy::{copy_and_transform_solid, copy_solid};
use brepkit_operations::measure::{solid_bounding_box, solid_volume};
use brepkit_operations::tessellate::tessellate_solid;
use brepkit_operations::validate::{Severity, validate_solid};
use brepkit_topology::builder::{make_face_from_wire, make_polygon_wire};
use brepkit_topology::explorer::{solid_edges, solid_faces};
use brepkit_topology::shell::Shell;
use brepkit_topology::solid::Solid;
use brepkit_topology::{SolidId as Made, Topology};
use generator::{
    Edge, EdgeId, EdgeKind, Face, Failed, Kernel, Measure, Mesh, Placed, Placement, Side, SolidId,
};
use glam::DVec3;

/// How far a volume's triangles may be from the faces brepkit measures by
/// meshing. It integrates the flat, the round and extruded Béziers exactly,
/// whatever this is.
const MEASURED_WITHIN: f64 = 1e-4;

/// One design's solids, in brepkit.
#[derive(Default)]
pub struct Brepkit {
    topo: Topology,
    /// By their ids.
    solids: Vec<Kept>,
    /// Whether a mesh's answer will do: see [`Brepkit::rough`].
    rough: bool,
}

/// A solid, twice. A boolean leaves the faces it cuts in pieces, and
/// brepkit's booleans take those pieces, but not always the faces they
/// merge into: bars fused across each other, one by one, go to its mesh
/// booleans once the tops of those so far are one face.
#[derive(Clone, Copy)]
struct Kept {
    /// As a boolean left it, for the next.
    cut: Made,
    /// Its faces merged: what's measured, eased, meshed and written, and
    /// whose edges are picked. The same solid, if it has none to merge.
    whole: Made,
}

fn failed(doing: &'static str, why: impl Display) -> Failed {
    Failed {
        doing,
        why: why.to_string(),
    }
}

impl Brepkit {
    pub fn new() -> Self {
        Self::default()
    }

    /// One whose booleans take a mesh's answer where brepkit has no other,
    /// as it hasn't for two solids with most of their faces in each
    /// other's: a piece before and after a change. For what's only looked
    /// at, never printed: what such a boolean makes is in flat facets.
    pub fn rough() -> Self {
        Self {
            rough: true,
            ..Self::default()
        }
    }

    /// Never the mesh's answer, which brepkit then fails instead of making,
    /// unless this is [`Brepkit::rough`]; and no faces merged, which is for
    /// [`Kept::whole`].
    fn exact(&self) -> BooleanOptions {
        BooleanOptions {
            mesh_fallback: self.rough,
            unify_faces: false,
            ..BooleanOptions::default()
        }
    }

    fn kept(&self, doing: &'static str, id: SolidId) -> Result<Kept, Failed> {
        let kept = usize::try_from(id.0).ok().and_then(|i| self.solids.get(i));
        kept.copied()
            .ok_or_else(|| failed(doing, format!("no solid {}", id.0)))
    }

    fn keep(&mut self, kept: Kept) -> SolidId {
        self.solids.push(kept);
        SolidId(self.solids.len() as u64 - 1)
    }

    /// A solid brepkit made, if it is one.
    fn checked(&self, doing: &'static str, made: Made) -> Result<Made, Failed> {
        if self.topo.is_empty_solid(made) {
            return Err(failed(doing, generator::NOTHING));
        }
        let report = validate_solid(&self.topo, made).map_err(|e| failed(doing, e))?;
        let wrong: Vec<&str> = report
            .issues
            .iter()
            .filter(|issue| issue.severity == Severity::Error)
            .map(|issue| issue.description.as_str())
            .collect();
        if !wrong.is_empty() {
            let why = format!("brepkit made an invalid solid: {}", wrong.join("; "));
            return Err(failed(doing, why));
        }
        Ok(made)
    }

    /// What isn't a boolean's: with no faces in pieces.
    fn keep_checked(&mut self, doing: &'static str, made: Made) -> Result<SolidId, Failed> {
        let whole = self.checked(doing, made)?;
        Ok(self.keep(Kept { cut: whole, whole }))
    }

    /// What's a boolean's: its faces in pieces, and a copy with them merged.
    fn keep_cut(&mut self, doing: &'static str, made: Made) -> Result<SolidId, Failed> {
        let cut = self.checked(doing, made)?;
        // Merging is in place, and its copy is no use if it merges nothing
        // or breaks the solid.
        let merged = copy_solid(&mut self.topo, cut)
            .ok()
            .and_then(|copy| unify_same_domain(&mut self.topo, copy, &UnifyOptions::default()).ok())
            .filter(|(_, merged)| merged.faces_merged + merged.edges_merged > 0)
            .and_then(|(copy, _)| self.checked(doing, copy).ok());
        let whole = merged.unwrap_or(cut);
        Ok(self.keep(Kept { cut, whole }))
    }

    /// The solids a boolean is of, as the last ones left them.
    fn cuts(&self, doing: &'static str, solids: &[SolidId]) -> Result<Vec<Made>, Failed> {
        let cut = |&id| self.kept(doing, id).map(|kept| kept.cut);
        solids.iter().map(cut).collect()
    }

    /// A boolean, which fails if brepkit meshed its way to it. Not every
    /// path of its reads the option that declines to, so its count of the
    /// times it has is watched as well. What it makes is yet to be checked.
    fn exactly(
        &mut self,
        doing: &'static str,
        make: impl FnOnce(&mut Topology) -> Result<Made, OperationsError>,
    ) -> Result<Made, Failed> {
        let before = mesh_fallback_count();
        let made = make(&mut self.topo);
        if mesh_fallback_count() != before && !self.rough {
            let why = "brepkit fell back to a mesh boolean, which isn't exact";
            return Err(failed(doing, why));
        }
        made.map_err(|e| match e {
            OperationsError::EmptyResult { .. } => failed(doing, generator::NOTHING),
            e => failed(doing, e),
        })
    }

    /// An edge's id in brepkit, if it's one of this solid's.
    fn picked(
        &self,
        doing: &'static str,
        solid: Made,
        edges: &[EdgeId],
    ) -> Result<Vec<brepkit_topology::EdgeId>, Failed> {
        if edges.is_empty() {
            return Err(failed(doing, "no edges picked"));
        }
        let own: HashSet<usize> = solid_edges(&self.topo, solid)
            .map_err(|e| failed(doing, e))?
            .iter()
            .map(|edge| edge.index())
            .collect();
        edges
            .iter()
            .map(|id| {
                usize::try_from(id.0)
                    .ok()
                    .filter(|index| own.contains(index))
                    .and_then(|index| self.topo.edge_id_from_index(index))
                    .ok_or_else(|| failed(doing, format!("edge {} isn't this solid's", id.0)))
            })
            .collect()
    }
}

impl Kernel for Brepkit {
    fn extrude(&mut self, profile: &Placed, depth: f64) -> Result<SolidId, Failed> {
        let doing = "extrude";
        let normal = sketch::normal(&profile.plane).map_err(|e| failed(doing, e))?;
        if depth == 0.0 || !depth.is_finite() {
            return Err(failed(doing, "no depth"));
        }
        let mut prisms = Vec::new();
        for region in &profile.profile.regions {
            let face = sketch::face(&mut self.topo, region, &profile.plane)
                .map_err(|e| failed(doing, e))?;
            let along = sketch::vector(normal * depth.signum());
            let prism =
                brepkit_operations::extrude::extrude(&mut self.topo, face, along, depth.abs())
                    .map_err(|e| failed(doing, e))?;
            prisms.push(self.checked(doing, prism)?);
        }
        let alone = |kernel: &mut Self, prism: Made| {
            kernel.keep(Kept {
                cut: prism,
                whole: prism,
            })
        };
        match prisms[..] {
            [] => Err(failed(doing, "an empty profile")),
            [prism] => Ok(alone(self, prism)),
            // Regions that touch are fused, each lot of them; and the lots,
            // which are apart, made one solid of all their faces, with no
            // boolean to find that out. Fusing prisms that are apart is
            // slow, and slower the more sides they have: 20 s for the four
            // regions of the SET box's cards.
            _ => {
                let regions = &profile.profile.regions;
                let mut lots: Vec<Vec<usize>> = Vec::new();
                for i in 0..regions.len() {
                    let (with, apart): (Vec<_>, Vec<_>) = lots.into_iter().partition(|lot| {
                        lot.iter()
                            .any(|&j| sketch::touching(&regions[i], &regions[j]))
                    });
                    let mut lot: Vec<usize> = with.into_iter().flatten().collect();
                    lot.push(i);
                    lots = apart;
                    lots.push(lot);
                }
                let mut made = Vec::new();
                for lot in &lots {
                    made.push(match lot[..] {
                        [one] => alone(self, prisms[one]),
                        _ => {
                            let each: Vec<SolidId> =
                                lot.iter().map(|&i| alone(self, prisms[i])).collect();
                            self.fuse(&each).map_err(|e| failed(doing, e.why))?
                        }
                    });
                }
                if let [one] = made[..] {
                    return Ok(one);
                }
                let mut faces = Vec::new();
                for &lot in &made {
                    let lot = self.kept(doing, lot)?.whole;
                    faces.extend(solid_faces(&self.topo, lot).map_err(|e| failed(doing, e))?);
                }
                let shell = Shell::new(faces).map_err(|e| failed(doing, e))?;
                let shell = self.topo.add_shell(shell);
                let all = self.topo.add_solid(Solid::new(shell, Vec::new()));
                self.keep_checked(doing, all)
            }
        }
    }

    fn skin(&mut self, sections: &[Placed], apex: Option<DVec3>) -> Result<SolidId, Failed> {
        let doing = "skin";
        let mut faces = Vec::new();
        for section in sections {
            let [region] = &section.profile.regions[..] else {
                return Err(failed(doing, "a section not all in one"));
            };
            let face = sketch::face(&mut self.topo, region, &section.plane);
            faces.push(face.map_err(|e| failed(doing, e))?);
        }
        let apex = apex.map(|p| brepkit_math::vec::Point3::new(p.x, p.y, p.z));
        let made =
            brepkit_operations::loft::loft_smooth_with_points(&mut self.topo, &faces, None, apex)
                .map_err(|e| failed(doing, e))?;
        self.keep_checked(doing, made)
    }

    fn facets(&mut self, points: &[DVec3], triangles: &[[u32; 3]]) -> Result<SolidId, Failed> {
        let doing = "facets";
        let mesh = brepkit_operations::tessellate::TriangleMesh {
            positions: points
                .iter()
                .map(|p| brepkit_math::vec::Point3::new(p.x, p.y, p.z))
                .collect(),
            // Not read: a triangle faces the way its corners turn.
            normals: vec![brepkit_math::vec::Vec3::new(0.0, 0.0, 1.0); points.len()],
            indices: triangles.iter().flatten().copied().collect(),
        };
        let made = brepkit_io::stl::import::import_mesh(&mut self.topo, &mesh, 1e-7)
            .map_err(|e| failed(doing, e))?;
        self.keep_checked(doing, made)
    }

    fn dump(&self, solid: SolidId) -> Result<Vec<u8>, Failed> {
        let doing = "dump";
        let kept = self.kept(doing, solid)?;
        let of = |made| serialize_solid(&self.topo, made).map_err(|e| failed(doing, e));
        // As a boolean left it, and then, if it's another, with its faces
        // merged: how long the first is, the first, and the other.
        let cut = of(kept.cut)?;
        let mut dump = (cut.len() as u64).to_le_bytes().to_vec();
        dump.extend(cut);
        if kept.whole != kept.cut {
            dump.extend(of(kept.whole)?);
        }
        Ok(dump)
    }

    fn load(&mut self, dump: &[u8]) -> Result<SolidId, Failed> {
        let doing = "load";
        let cut_off = || failed(doing, "the dump is cut off");
        let (long, rest) = dump.split_first_chunk::<8>().ok_or_else(cut_off)?;
        let long = usize::try_from(u64::from_le_bytes(*long)).map_err(|_| cut_off())?;
        let (cut, whole) = rest.split_at_checked(long).ok_or_else(cut_off)?;
        let mut of = |bytes| deserialize_solid(bytes, &mut self.topo).map_err(|e| failed(doing, e));
        let cut = of(cut)?;
        let whole = if whole.is_empty() { cut } else { of(whole)? };
        Ok(self.keep(Kept { cut, whole }))
    }

    fn scaled(&mut self, solid: SolidId, by: f64, about: DVec3) -> Result<SolidId, Failed> {
        let doing = "scaled";
        if by <= 0.0 || !by.is_finite() {
            return Err(failed(doing, "a scale of nothing or less"));
        }
        let whole = self.kept(doing, solid)?.whole;
        let at = about * (1.0 - by);
        let matrix = Mat4([
            [by, 0.0, 0.0, at.x],
            [0.0, by, 0.0, at.y],
            [0.0, 0.0, by, at.z],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        let made = copy_and_transform_solid(&mut self.topo, whole, &matrix)
            .map_err(|e| failed(doing, e))?;
        self.keep_checked(doing, made)
    }

    fn revolve(
        &mut self,
        profile: &Placed,
        origin: DVec3,
        along: DVec3,
        degrees: f64,
    ) -> Result<SolidId, Failed> {
        let doing = "revolve";
        let [region] = &profile.profile.regions[..] else {
            return Err(failed(doing, "a profile not all in one"));
        };
        let face =
            sketch::face(&mut self.topo, region, &profile.plane).map_err(|e| failed(doing, e))?;
        let origin = brepkit_math::vec::Point3::new(origin.x, origin.y, origin.z);
        let turned = brepkit_operations::revolve::revolve(
            &mut self.topo,
            face,
            origin,
            sketch::vector(along),
            degrees.to_radians(),
        )
        .map_err(|e| failed(doing, e))?;
        self.keep_checked(doing, turned)
    }

    fn loft(&mut self, sections: &[Placed]) -> Result<SolidId, Failed> {
        let doing = "loft";
        let mut outlines = Vec::new();
        for section in sections {
            let [region] = &section.profile.regions[..] else {
                return Err(failed(doing, "a section isn't one outline"));
            };
            if !region.holes.is_empty() {
                return Err(failed(doing, "a section has a hole"));
            }
            let arcs = sketch::arcs(&region.outline).map_err(|e| failed(doing, e))?;
            outlines.push((region, &section.plane, arcs));
        }
        let Some((_, _, first)) = outlines.first() else {
            return Err(failed(doing, "it has no sections"));
        };
        if outlines.iter().any(|(_, _, arcs)| arcs != first) {
            return Err(failed(doing, "its sections differ in their sides"));
        }
        let round: usize = outlines
            .iter()
            .map(|(_, _, arcs)| arcs.iter().filter(|&&arc| arc).count())
            .sum();
        let mut faces = Vec::new();
        for &(region, plane, _) in &outlines {
            if round > 0 {
                // With its arcs: brepkit joins sections alike in their
                // sides arc to arc.
                faces.push(
                    sketch::face(&mut self.topo, region, plane).map_err(|e| failed(doing, e))?,
                );
                continue;
            }
            let corners = sketch::corners(&region.outline, plane).map_err(|e| failed(doing, e))?;
            let wire = make_polygon_wire(&mut self.topo, &corners, sketch::NEAR)
                .map_err(|e| failed(doing, e))?;
            faces.push(make_face_from_wire(&mut self.topo, wire).map_err(|e| failed(doing, e))?);
        }
        let made =
            brepkit_operations::loft::loft(&mut self.topo, &faces).map_err(|e| failed(doing, e))?;
        // Where it can't join arcs, brepkit joins their chords instead, and
        // says nothing: so every arc drawn is to be there still.
        let kept = edges::of(&self.topo, made).map_err(|e| failed(doing, e))?;
        let kept = kept.iter().filter(|e| e.kind != EdgeKind::Line).count();
        if kept < round {
            return Err(failed(doing, "its arcs came out as their chords"));
        }
        self.keep_checked(doing, made)
    }

    fn fuse(&mut self, solids: &[SolidId]) -> Result<SolidId, Failed> {
        let doing = "fuse";
        let [first, rest @ ..] = &self.cuts(doing, solids)?[..] else {
            return Err(failed(doing, "nothing to fuse"));
        };
        if rest.is_empty() {
            return self.placed(solids[0], &Placement::IDENTITY);
        }
        // One after another, not brepkit's `fuse_all` of them all at once.
        // Bars crossing in a grid, n each way, their tops level, come out
        // the same either way, faces and all; at once was quicker for a few
        // (0.33 s against 0.42 s for n = 10) and slower for many (17.6 s
        // against 11.1 s for n = 30). And it has no option to decline its
        // mesh booleans, so it would make one before it's refused here.
        // Only the last is checked for a solid: each took half as long again.
        let fused = rest.iter().try_fold(*first, |fused, &next| {
            let exact = self.exact();
            self.exactly(doing, |topo| {
                boolean_with_options(topo, BooleanOp::Fuse, fused, next, exact)
            })
        })?;
        self.keep_cut(doing, fused)
    }

    fn cut(&mut self, solid: SolidId, tools: &[SolidId]) -> Result<SolidId, Failed> {
        let doing = "cut";
        let solid = self.kept(doing, solid)?.cut;
        let tools = self.cuts(doing, tools)?;
        let exact = self.exact();
        let cut = match tools[..] {
            [] => return Err(failed(doing, "nothing to cut with")),
            [tool] => self.exactly(doing, |topo| {
                boolean_with_options(topo, BooleanOp::Cut, solid, tool, exact)
            }),
            // All at once: 900 holes in a quarter of a second, against 50
            // one at a time.
            _ => self.exactly(doing, |topo| compound_cut(topo, solid, &tools, exact)),
        }?;
        self.keep_cut(doing, cut)
    }

    fn common(&mut self, a: SolidId, b: SolidId) -> Result<SolidId, Failed> {
        let doing = "common";
        let (a, b) = (self.kept(doing, a)?.cut, self.kept(doing, b)?.cut);
        let exact = self.exact();
        let common = self.exactly(doing, |topo| {
            boolean_with_options(topo, BooleanOp::Intersect, a, b, exact)
        })?;
        self.keep_cut(doing, common)
    }

    fn chamfer(
        &mut self,
        solid: SolidId,
        edges: &[EdgeId],
        distance: f64,
    ) -> Result<SolidId, Failed> {
        let doing = "chamfer";
        let solid = self.kept(doing, solid)?.whole;
        let edges = self.picked(doing, solid, edges)?;
        let made = brepkit_operations::chamfer::chamfer(&mut self.topo, solid, &edges, distance)
            .map_err(|e| failed(doing, e))?;
        self.keep_checked(doing, made)
    }

    fn fillet(&mut self, solid: SolidId, edges: &[EdgeId], radius: f64) -> Result<SolidId, Failed> {
        let doing = "fillet";
        let solid = self.kept(doing, solid)?.whole;
        let edges = self.picked(doing, solid, edges)?;
        // Not `fillet::fillet`, which is deprecated, and hands back invalid
        // solids as if they were fine.
        let made =
            fillet_v2(&mut self.topo, solid, &edges, radius).map_err(|e| failed(doing, e))?;
        if let Some((_, why)) = made.failed.first() {
            let (missed, of) = (made.failed.len(), edges.len());
            let why = format!("{missed} of {of} edges not rounded: {why}");
            return Err(failed(doing, why));
        }
        if made.is_partial {
            return Err(failed(doing, "not every edge was rounded"));
        }
        self.keep_checked(doing, made.solid)
    }

    fn placed(&mut self, solid: SolidId, by: &Placement) -> Result<SolidId, Failed> {
        let doing = "placed";
        let kept = self.kept(doing, solid)?;
        let by = by.as_affine();
        let (m, t) = (by.matrix3, by.translation);
        let matrix = Mat4([
            [m.x_axis.x, m.y_axis.x, m.z_axis.x, t.x],
            [m.x_axis.y, m.y_axis.y, m.z_axis.y, t.y],
            [m.x_axis.z, m.y_axis.z, m.z_axis.z, t.z],
            [0.0, 0.0, 0.0, 1.0],
        ]);
        let mut copies = [kept.whole, kept.cut].map(|solid| {
            let made = copy_and_transform_solid(&mut self.topo, solid, &matrix)
                .map_err(|e| failed(doing, e))?;
            self.checked(doing, made)
        });
        if kept.cut == kept.whole {
            copies[1] = copies[0].clone();
        }
        let [whole, cut] = copies;
        Ok(self.keep(Kept {
            cut: cut?,
            whole: whole?,
        }))
    }

    fn edges(&self, solid: SolidId) -> Result<Vec<Edge>, Failed> {
        let doing = "edges";
        let solid = self.kept(doing, solid)?.whole;
        edges::of(&self.topo, solid).map_err(|e| failed(doing, e))
    }

    fn faces(&self, solid: SolidId) -> Result<Vec<Face>, Failed> {
        let doing = "faces";
        let solid = self.kept(doing, solid)?.whole;
        edges::faces(&self.topo, solid, MEASURED_WITHIN).map_err(|e| failed(doing, e))
    }

    fn measure(&self, solid: SolidId) -> Result<Measure, Failed> {
        let doing = "measure";
        let solid = self.kept(doing, solid)?.whole;
        let volume =
            solid_volume(&self.topo, solid, MEASURED_WITHIN).map_err(|e| failed(doing, e))?;
        let bounds = solid_bounding_box(&self.topo, solid).map_err(|e| failed(doing, e))?;
        let corner = |p: brepkit_math::vec::Point3| DVec3::new(p.x(), p.y(), p.z());
        Ok(Measure {
            volume,
            bounds: [corner(bounds.min), corner(bounds.max)],
        })
    }

    fn sides(&self, solid: SolidId, points: &[DVec3], tolerance: f64) -> Result<Vec<Side>, Failed> {
        let doing = "sides";
        let solid = self.kept(doing, solid)?.whole;
        // The solid's faces are sorted into a tree once, for all the points:
        // asked one at a time, they're sorted again for each.
        let asked = SolidClassifier::new(&self.topo, solid).map_err(|e| failed(doing, e))?;
        let options = ClassifyOptions {
            tolerance,
            ..ClassifyOptions::default()
        };
        points
            .iter()
            .map(|p| {
                let point = brepkit_math::vec::Point3::new(p.x, p.y, p.z);
                let side = asked
                    .classify(point, &options)
                    .map_err(|e| failed(doing, e))?;
                Ok(match side {
                    PointClassification::Inside => Side::Inside,
                    PointClassification::Outside => Side::Outside,
                    PointClassification::OnBoundary => Side::On,
                })
            })
            .collect()
    }

    fn apart(&self, a: SolidId, b: SolidId) -> Result<(f64, [DVec3; 2]), Failed> {
        let doing = "apart";
        let (a, b) = (self.kept(doing, a)?.whole, self.kept(doing, b)?.whole);
        let nearest = brepkit_check::distance::solid_to_solid(&self.topo, a, b)
            .map_err(|e| failed(doing, e))?;
        let point = |p: brepkit_math::vec::Point3| DVec3::new(p.x(), p.y(), p.z());
        Ok((
            nearest.distance,
            [point(nearest.point_a), point(nearest.point_b)],
        ))
    }

    fn bounds(&self, solid: SolidId) -> Result<[DVec3; 2], Failed> {
        let doing = "bounds";
        let solid = self.kept(doing, solid)?.whole;
        let bounds = solid_bounding_box(&self.topo, solid).map_err(|e| failed(doing, e))?;
        let corner = |p: brepkit_math::vec::Point3| DVec3::new(p.x(), p.y(), p.z());
        Ok([corner(bounds.min), corner(bounds.max)])
    }

    fn mesh(&self, solid: SolidId, tolerance: f64) -> Result<Mesh, Failed> {
        let doing = "mesh";
        let solid = self.kept(doing, solid)?.whole;
        let made = tessellate_solid(&self.topo, solid, tolerance).map_err(|e| failed(doing, e))?;
        let mesh = Mesh {
            points: made
                .positions
                .iter()
                .map(|p| DVec3::new(p.x(), p.y(), p.z()))
                .collect(),
            triangles: made.indices.as_chunks::<3>().0.to_vec(),
        };
        if !closed(&mesh) {
            return Err(failed(doing, "brepkit's mesh of it isn't closed"));
        }
        Ok(mesh)
    }

    fn step(&self, solids: &[SolidId]) -> Result<Vec<u8>, Failed> {
        let doing = "step";
        let solids: Vec<Made> = solids
            .iter()
            .map(|&id| self.kept(doing, id).map(|kept| kept.whole))
            .collect::<Result<_, _>>()?;
        brepkit_io::step::write_step(&self.topo, &solids)
            .map(String::into_bytes)
            .map_err(|e| failed(doing, e))
    }
}

/// Whether each triangle's every side is another's, the other way: no gaps,
/// none inside out, and no three meeting at an edge.
fn closed(mesh: &Mesh) -> bool {
    let mut sides: HashMap<(u32, u32), u32> = HashMap::new();
    for &[a, b, c] in &mesh.triangles {
        for side in [(a, b), (b, c), (c, a)] {
            *sides.entry(side).or_default() += 1;
        }
    }
    !sides.is_empty()
        && sides
            .iter()
            .all(|(&(a, b), &n)| n == 1 && a != b && sides.get(&(b, a)) == Some(&1))
}
