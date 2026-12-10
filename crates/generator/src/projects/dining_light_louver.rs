//! Honeycomb louver for the down-facing side of the dining table light.
//!
//! x is along the light, y is across it, z is up (into the light). Printed
//! as modeled. The honeycomb sits up inside the light; flat tabs at the
//! bottom reach out under the wood sides and take a screw each, driven up
//! from below.

use glam::{DVec2, dvec2};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    Design, Draw, Failed, Invalid, Object, OrcaSettings, Outline, Piece, Plane, Printer, Profile,
    Project, Region, Segment, Solid,
};

/// The light, and the louver in it, in millimeters.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    /// Interior width of the prism.
    pub interior_width: f64,
    /// Total side-to-side slop.
    pub fit_clearance: f64,
    pub length: f64,
    /// Cell opening, across flats. Flats face across the light, so this is
    /// the tighter direction; along the light the cutoff is about 4 degrees
    /// wider.
    pub cell: f64,
    /// Louver depth. Cutoff from straight down is atan(cell / depth).
    pub depth: f64,
    pub wall: f64,
    /// Cells in the middle of the louver are stretched this much along the
    /// light, to let more light through. Shielding across the table is
    /// unchanged; only people sitting in line with the light lose some. 1 is
    /// regular hexagons.
    pub stretch: f64,
    /// Regular cells are kept for this far in from each end.
    pub end_length: f64,
    /// Length over which the stretch eases in.
    pub ramp_length: f64,
    /// The frame: along the sides, and across the ends.
    pub rail: f64,
    pub end: f64,
    /// Flat tabs stick out under the bottom edge of the wood sides; screws
    /// go up through them into the wood.
    pub tabs_per_side: u32,
    pub tab_width: f64,
    pub tab_thickness: f64,
    /// Thickness of the wood sides. The screw is centered in it.
    pub side: f64,
    /// The screw's hole.
    pub screw: f64,
    /// Tab center to the end of the louver, for the outermost tabs.
    pub tab_inset: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            // 4 15/16 in.
            interior_width: 125.4,
            fit_clearance: 0.6,
            length: 265.0,
            cell: 10.0,
            // The light is 50 in above a 37 in wide table: the table edge is
            // 20 degrees out, a seated eye roughly 31, so aim for about 30.
            depth: 17.0,
            wall: 0.6,
            stretch: 2.0,
            // 0 for this test piece; the full-length light will want regular
            // cells at its two ends.
            end_length: 0.0,
            ramp_length: 0.0,
            rail: 3.0,
            end: 1.2,
            tabs_per_side: 3,
            tab_width: 16.0,
            tab_thickness: 3.0,
            // 3/4 in.
            side: 19.0,
            // Clearance for a #6 / 3.5 mm wood screw.
            screw: 4.0,
            tab_inset: 25.0,
        }
    }
}

/// A convex polygon's sides each moved in by d, its corners kept sharp.
fn shrunk(points: &[DVec2], d: f64) -> Vec<DVec2> {
    let n = points.len();
    let area: f64 = (0..n)
        .map(|i| points[i].perp_dot(points[(i + 1) % n]))
        .sum();
    let sign = area.signum();
    let inward = |a: DVec2, b: DVec2| (sign * dvec2(a.y - b.y, b.x - a.x)).normalize();
    (0..n)
        .map(|i| {
            let p = points[i];
            let before = inward(points[(i + n - 1) % n], p);
            let after = inward(p, points[(i + 1) % n]);
            p + (before + after) * (d / (1.0 + before.dot(after)))
        })
        .collect()
}

impl Params {
    fn width(&self) -> f64 {
        self.interior_width - self.fit_clearance
    }

    fn pitch(&self) -> f64 {
        self.cell + self.wall
    }

    // The hex grid is laid out unstretched along u, then mapped to x:
    // stretched in the middle, eased over the ramp, unstretched at the ends.

    fn mid_x(&self) -> f64 {
        (self.length / 2.0 - self.end_length - self.ramp_length).max(0.0)
    }

    fn mid_u(&self) -> f64 {
        self.mid_x() / self.stretch
    }

    fn ramp_u(&self) -> f64 {
        self.ramp_length * 2.0 / (self.stretch + 1.0)
    }

    fn warp(&self, u: f64) -> f64 {
        let (a, stretch) = (u.abs(), self.stretch);
        let (mid_u, ramp_u) = (self.mid_u(), self.ramp_u());
        let t = a - mid_u;
        let x = if a <= mid_u {
            stretch * a
        } else if t <= ramp_u {
            self.mid_x() + stretch * t - (stretch - 1.0) * t * t / (2.0 * ramp_u)
        } else {
            self.mid_x() + self.ramp_length + t - ramp_u
        };
        x.copysign(u)
    }

    /// The outline of every cell's opening, cut off where the frame begins.
    fn cells(&self) -> Result<Vec<Outline>, Failed> {
        // Flats face +-y, columns step along u.
        let pitch = self.pitch();
        let r = pitch / 3_f64.sqrt();
        let du = pitch * 3_f64.sqrt() / 2.0;
        let nu = ((self.mid_u() + self.ramp_u() + self.end_length) / du).ceil() as i32 + 1;
        let ny = (self.width() / 2.0 / pitch).ceil() as i32 + 1;
        let half = dvec2(self.length / 2.0 - self.end, self.width() / 2.0 - self.rail);
        let inside = Profile::polygon(&[
            dvec2(-half.x, -half.y),
            dvec2(half.x, -half.y),
            dvec2(half.x, half.y),
            dvec2(-half.x, half.y),
        ]);
        let mut outlines = Vec::new();
        for i in -nu..=nu {
            for j in -ny..=ny {
                let cu = f64::from(i) * du;
                let cy = (f64::from(j) + if i % 2 == 0 { 0.0 } else { 0.5 }) * pitch;
                let corners: Vec<DVec2> = (0..6)
                    .map(|k| {
                        let (sin, cos) = f64::from(60 * k).to_radians().sin_cos();
                        dvec2(self.warp(cu + r * cos), cy + r * sin)
                    })
                    .collect();
                let within = |p: &DVec2| p.abs().cmplt(half).all();
                if !corners.iter().any(within) {
                    continue;
                }
                let opening = Profile::polygon(&shrunk(&corners, self.wall / 2.0));
                // Only the cells at the frame want cutting.
                if corners.iter().all(|p| p.abs().cmple(half).all()) {
                    outlines.extend(opening.regions.into_iter().map(|r| r.outline));
                } else {
                    let cut = opening.intersection(&inside)?;
                    outlines.extend(cut.regions.into_iter().map(|r| r.outline));
                }
            }
        }
        Ok(outlines)
    }

    /// One face, with a hole for each cell, drawn up: no cell is cut from a
    /// solid.
    fn honeycomb(&self, draw: &Draw) -> Result<Solid, Failed> {
        let half = dvec2(self.length, self.width()) / 2.0;
        let frame = Profile::polygon(&[
            dvec2(-half.x, -half.y),
            dvec2(half.x, -half.y),
            dvec2(half.x, half.y),
            dvec2(-half.x, half.y),
        ]);
        let face = Profile {
            regions: vec![Region {
                outline: frame.regions[0].outline.clone(),
                holes: self.cells()?,
            }],
        };
        draw.extrude(&face.on(Plane::XY), self.depth)
    }

    /// A tab centered on `x`, reaching out in -y from the wall's inside
    /// face: a rectangle as far as the honeycomb's side, which stands in
    /// from the wall, rounded about its screw.
    fn tab(&self, x: f64) -> Profile {
        let wall = -self.interior_width / 2.0;
        let (half, root) = (self.tab_width / 2.0, self.fit_clearance / 2.0);
        let screw = dvec2(x, wall - self.side / 2.0);
        let outline = Outline {
            start: dvec2(x + half, wall + root),
            segments: vec![
                Segment::Line {
                    to: dvec2(x - half, wall + root),
                },
                Segment::Line {
                    to: screw - half * DVec2::X,
                },
                Segment::Arc {
                    to: screw + half * DVec2::X,
                    center: screw,
                    clockwise: false,
                },
                Segment::Line {
                    to: dvec2(x + half, wall + root),
                },
            ],
        };
        let hole = Profile::circle(screw, self.screw / 2.0);
        Profile {
            regions: vec![Region {
                outline,
                holes: vec![hole.regions[0].outline.clone()],
            }],
        }
    }

    fn louver(&self, draw: &Draw) -> Result<Solid, Failed> {
        let span = self.length - 2.0 * self.tab_inset;
        let mut parts = vec![self.honeycomb(draw)?];
        for k in 0..self.tabs_per_side {
            let between = f64::from(self.tabs_per_side.max(2) - 1);
            let near = self.tab(-span / 2.0 + f64::from(k) * span / between);
            // The far side's are the near side's, turned about the middle.
            for tab in [near.turned(180.0), near] {
                parts.push(draw.extrude(&tab.on(Plane::XY), self.tab_thickness)?);
            }
        }
        draw.fuse(&parts)
    }
}

pub struct DiningLightLouver;

impl Project for DiningLightLouver {
    type Params = Params;

    fn name(&self) -> &'static str {
        "dining-light-louver"
    }

    fn description(&self) -> &'static str {
        "A honeycomb louver for the down-facing side of the dining table light"
    }

    fn design(&self, params: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let wrong = |field: &str, why: &str| {
            Err(Invalid {
                field: field.into(),
                why: why.into(),
            })
        };
        let p = params;
        for (field, value) in [
            ("cell", p.cell),
            ("depth", p.depth),
            ("wall", p.wall),
            ("length", p.length),
            ("tab_thickness", p.tab_thickness),
        ] {
            if value <= 0.0 {
                return wrong(field, "it must be more than nothing");
            }
        }
        if p.stretch < 1.0 {
            return wrong("stretch", "cells are stretched, not squeezed: 1 or more");
        }
        if p.width() <= 2.0 * p.rail || p.length <= 2.0 * p.end {
            return wrong("interior_width", "the frame leaves no room for cells");
        }
        if p.screw >= p.tab_width {
            return wrong("screw", "its hole is wider than the tab");
        }
        let across = |cell: f64| (cell / p.depth).atan().to_degrees();
        let description = format!(
            "Honeycomb louver, with tabs to screw it in: its cutoff is {:.1} degrees from \
             straight down across flats, and {:.1} across corners",
            across(p.cell),
            across(p.cell * 2.0 / 3_f64.sqrt()),
        );
        let of = params.clone();
        Ok(Design {
            objects: vec![Object {
                name: "print".into(),
                description,
                draw: Box::new(move |draw| {
                    Ok(vec![
                        Piece::builder()
                            .solid(of.louver(draw)?)
                            .name("print")
                            .build(),
                    ])
                }),
                count: 1,
                settings: OrcaSettings::default(),
                tuning: Vec::new(),
                skip_audit: Vec::new(),
            }],
            ..Design::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_is_stretched_in_the_middle_and_not_at_the_ends() {
        let p = Params {
            end_length: 20.0,
            ramp_length: 30.0,
            ..Params::default()
        };
        // Twice as far in the middle; one for one at the ends; and no jump
        // where the ramp begins or ends.
        assert_eq!(p.warp(10.0), 20.0);
        assert_eq!(p.warp(-10.0), -20.0);
        let end = p.mid_u() + p.ramp_u();
        assert!((p.warp(end + 5.0) - p.warp(end) - 5.0).abs() < 1e-9);
        assert!((p.warp(end) - (p.length / 2.0 - p.end_length)).abs() < 1e-9);
    }

    #[test]
    fn what_cant_be_a_louver_names_the_measure() {
        use serde_json::json;
        for (params, field) in [
            (json!({"stretch": 0.5}), "stretch"),
            (json!({"screw": 20}), "screw"),
            (json!({"rail": 70}), "interior_width"),
        ] {
            let wrong = crate::DynProject::design(&DiningLightLouver, &params, &Printer::u1());
            let wrong = wrong.err().unwrap();
            assert!(format!("{wrong:?}").contains(field), "{wrong:?}");
        }
    }
}
