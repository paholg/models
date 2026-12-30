//! A wall plate that holds an M5Stack PaperS3 over a USB outlet.
//!
//! The plate covers a row of gangs, one of them the outlet, and a frame on
//! it holds the PaperS3, USB edge up, over that outlet. The PaperS3 slides up
//! a channel in the frame into a USB plug, whose ribbon goes back through a
//! slot to the outlet, then a cap goes on under it, held by two M3 socket
//! head screws through its face into heat-set inserts in the shelf behind
//! it. Lips on the frame's sides and top, and one on the cap, cover the
//! PaperS3's bezel.
//!
//! The plate prints back down, as it is on the wall; the cap face down.
//!
//! x is right, y is up, z is out from the wall, the wall at z = 0. Gang 0 is
//! the leftmost, centered on the origin. The frame, the cap and the PaperS3
//! are drawn with the PaperS3 centered on the origin, and put on the plate
//! by `on_frame`.
//!
//! The view "assembly" is the plate on the wall, the PaperS3 in it.

use std::rc::Rc;

use glam::{DVec2, DVec3, dvec2, dvec3};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    Design, Draw, Edge, Failed, Invalid, Kind, Object, OrcaSettings, Piece, Placement, Plane,
    Printer, Profile, Project, Skip, Solid, View,
};

// Wall devices

const GANG_PITCH: f64 = 46.04;
/// Plate edge to the center of the outermost gang.
const END_MARGIN: f64 = 34.93;
const STD_PLATE_H: f64 = 114.3;
const ROCKER_OPENING: [f64; 2] = [33.6, 67.0];
const ROCKER_SCREW_SPACING: f64 = 83.34;
const TOGGLE_OPENING: [f64; 2] = [10.3, 23.8];
const TOGGLE_SCREW_SPACING: f64 = 60.33;
/// #6-32 oval head screws, countersunk flush.
const SCREW_D: f64 = 3.6;
const SCREW_HEAD_D: f64 = 7.2;
const SCREW_HEAD_ANGLE: f64 = 82.0;
/// The openings' corners.
const OPENING_R: f64 = 1.0;

// Plate

const PLATE_T: f64 = 3.0;
/// Plate left between the frame and a neighboring opening.
const MIN_WEB: f64 = 3.0;
const EDGE_CHAMFER: f64 = 0.8;
/// Off the edges on the bed, against elephant's foot, and the mouths of
/// openings and holes.
const SMALL_CHAMFER: f64 = 0.4;

// Frame

const WALL: f64 = 1.6;
const LIP_T: f64 = 1.0;
/// How far the lips cover the PaperS3's bezel.
const LIP_OVERLAP: f64 = 2.0;
/// Width of the ledges the PaperS3's back rests on.
const PAD_W: f64 = 2.0;
/// Space between the outlet's face and the PaperS3's back: the outlet
/// plug's height.
const CABLE_GAP: f64 = 2.0;
/// Material above the plug's pocket.
const FLOOR_T: f64 = 1.2;

// Cap

/// Its height below the PaperS3. The frame's top rim matches it.
const CAP_H: f64 = 9.0;
/// Screw x from the frame's center.
const CAP_SCREW_X: f64 = 25.0;
const INSERT_D: f64 = 4.0;
const INSERT_L: f64 = 5.7;
const M3_CLEAR_D: f64 = 3.4;
/// Counterbore for the screw's head.
const M3_HEAD_D: f64 = 6.0;
const M3_HEAD_H: f64 = 3.2;

// USB plug at the PaperS3

/// Width along the PaperS3's edge.
const PLUG_W: f64 = 12.8;
/// How far it sticks out above the PaperS3.
const PLUG_H: f64 = 2.0;
const PLUG_CLEAR: f64 = 0.2;

const BTN_GROOVE: f64 = 1.0;

// PaperS3, USB edge up, seen from the front

const DEV_W: f64 = 67.0;
const DEV_H: f64 = 121.5;
const DEV_T: f64 = 7.7;
const DEV_R: f64 = 3.0;
/// USB port x from the PaperS3's center.
const USB_X: f64 = 22.0;
/// The power button is on the left edge. Its z range is from the back.
const BTN_FROM_TOP: f64 = 21.2;
const BTN_LEN: f64 = 10.8;
const BTN_Z: [f64; 2] = [1.3, 6.1];
const BTN_PROUD: f64 = 0.7;

const DEV_TOP: f64 = DEV_H / 2.0;
const DEV_BOT: f64 = -DEV_H / 2.0;
const CAP_CY: f64 = DEV_BOT - CAP_H / 2.0;
const BTN_Y: f64 = DEV_TOP - BTN_FROM_TOP;

/// The wall it goes on, and how the PaperS3 fits it.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    /// USB port x from the outlet's center. The frame moves to match. The
    /// default is for the Legrand outlet mounted with its ground holes up,
    /// which keeps the frame symmetric about the PaperS3. The sign flips when
    /// the outlet is mounted with its ground holes down.
    pub usb_offset: f64,
    /// Gangs, left to right: P = PaperS3 (first or last), R = rocker, T =
    /// toggle, B = blank.
    pub gangs: String,
    /// Height of the outlet's face above the wall, measured from the back of
    /// the outlet's metal ears to the front of its raised USB panel.
    pub outlet_face_z: f64,
    /// Beside the PaperS3, in its channel.
    pub clear_side: f64,
    /// Above it.
    pub clear_end: f64,
    /// In front of it, under the lips.
    pub clear_depth: f64,
    /// Around the cap.
    pub cap_clear: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            usb_offset: 7.4,
            gangs: "PR".into(),
            outlet_face_z: 9.9,
            clear_side: 0.2,
            clear_end: 0.2,
            clear_depth: 0.3,
            cap_clear: 0.2,
        }
    }
}

/// A gang's opening and how far apart its screws are, if it has them.
fn device(gang: char) -> Option<([f64; 2], f64)> {
    match gang {
        'R' => Some((ROCKER_OPENING, ROCKER_SCREW_SPACING)),
        'T' => Some((TOGGLE_OPENING, TOGGLE_SCREW_SPACING)),
        _ => None,
    }
}

fn gang_x(i: usize) -> f64 {
    i as f64 * GANG_PITCH
}

/// A rounded rectangle about a point.
fn rrect(at: DVec2, w: f64, h: f64, r: f64) -> Profile {
    Profile::rounded_rectangle(at, dvec2(w, h), r)
}

/// Whether an edge lies at this height.
fn level(edge: &Edge, z: f64) -> bool {
    let at = |p: DVec3| (p.z - z).abs() < 1e-6;
    at(edge.middle) && edge.ends.into_iter().all(at)
}

/// The plate's measures, worked out from its parameters. With the PaperS3
/// centered on the origin: the heights of its back, its front, the lips'
/// undersides and the frame's front.
struct Plate {
    p: Params,
    gangs: Vec<char>,
    /// Which gang the PaperS3 is over.
    paper: usize,
    z_back: f64,
    z_dev_front: f64,
    z_chan: f64,
    z_top: f64,
    chan_x: f64,
    lip_x: f64,
    frame_r: f64,
    /// The top of the plug's pocket, above the PaperS3, in the frame.
    pocket_y1: f64,
    frame_x: [f64; 2],
    frame_y: [f64; 2],
    /// The frame's center, on the plate.
    frame_cx: f64,
    plate_x: [f64; 2],
    plate_h: f64,
}

impl Plate {
    fn new(p: &Params) -> Result<Self, Invalid> {
        let wrong = |field: &str, why: &str| Invalid {
            field: field.into(),
            why: why.into(),
        };
        let gangs: Vec<char> = p.gangs.chars().collect();
        if gangs.iter().any(|g| !"PRTB".contains(*g)) {
            return Err(wrong("gangs", "each gang is one of P, R, T and B"));
        }
        if gangs.iter().filter(|&&g| g == 'P').count() != 1 {
            return Err(wrong("gangs", "it needs exactly one P"));
        }
        let paper = gangs.iter().position(|&g| g == 'P').unwrap_or(0);
        if paper != 0 && paper != gangs.len() - 1 {
            return Err(wrong("gangs", "P must be the first or last gang"));
        }
        if p.outlet_face_z < 0.0 {
            return Err(wrong(
                "outlet_face_z",
                "the outlet's face is in front of the wall",
            ));
        }
        let z_back = p.outlet_face_z + CABLE_GAP;
        let z_dev_front = z_back + DEV_T;
        let z_chan = z_dev_front + p.clear_depth;
        let chan_x = DEV_W / 2.0 + p.clear_side;
        let pocket_y1 = DEV_TOP + p.clear_end + PLUG_H + PLUG_CLEAR;
        let frame_y = [DEV_BOT - CAP_H, (pocket_y1 + FLOOR_T).max(DEV_TOP + CAP_H)];
        // Its edges about the PaperS3: each reaches out to cover the
        // outlet's opening under the PaperS3, should it need to.
        let frame_cx = gang_x(paper) + p.usb_offset - USB_X;
        let outlet_x = gang_x(paper) - frame_cx;
        let outlet_reach = ROCKER_OPENING[0] / 2.0 + MIN_WEB;
        let frame_x = [
            (-chan_x - WALL).min(outlet_x - outlet_reach),
            (chan_x + WALL).max(outlet_x + outlet_reach),
        ];
        Ok(Self {
            p: p.clone(),
            paper,
            z_back,
            z_dev_front,
            z_chan,
            z_top: z_chan + LIP_T,
            chan_x,
            lip_x: DEV_W / 2.0 - LIP_OVERLAP,
            frame_r: DEV_R + p.clear_side + WALL,
            pocket_y1,
            frame_x,
            frame_y,
            frame_cx,
            plate_x: [
                (gang_x(0) - END_MARGIN).min(frame_cx + frame_x[0]),
                (gang_x(gangs.len() - 1) + END_MARGIN).max(frame_cx + frame_x[1]),
            ],
            plate_h: STD_PLATE_H.max(frame_y[1] - frame_y[0]),
            gangs,
        })
    }

    fn frame_cy(&self) -> f64 {
        (self.frame_y[0] + self.frame_y[1]) / 2.0
    }

    /// From about the PaperS3 to where the frame is on the plate.
    fn on_frame(&self) -> Placement {
        Placement::moved(dvec3(self.frame_cx, -self.frame_cy(), 0.0))
    }

    /// Half the width of the cap's lip, which fits between the frame's lips.
    fn cap_lip_x(&self) -> f64 {
        self.lip_x - self.p.cap_clear
    }

    /// The height of the underside of the cap's lip.
    fn z_lip(&self) -> f64 {
        self.z_dev_front + self.p.cap_clear
    }

    /// The edges the plate leaves sharp on purpose.
    fn plate_skips(&self) -> Vec<Skip> {
        let [x0, x1] = self.frame_x.map(|x| x + self.frame_cx);
        let z_chan = self.z_chan;
        let seam_y = DEV_BOT + self.p.cap_clear - self.frame_cy();
        vec![
            Skip::on_bottom("The rims of the openings and screw holes lie against the wall"),
            Skip::new(
                "The PaperS3 and the cap cover the frame's insides, and the shelf's rim meets \
                 the cap",
                move |found, _| {
                    found.kind == Kind::Sharp
                        && (x0..=x1).contains(&found.at.x)
                        && found.high < z_chan + 1e-3
                },
            ),
            Skip::new(
                "The ends of the frame's side walls and lips meet the cap square, to close the \
                 seam",
                move |found, _| found.kind == Kind::Sharp && (found.at.y - seam_y).abs() < 1e-3,
            ),
        ]
    }

    /// The edges the cap leaves sharp on purpose.
    fn cap_skips(&self) -> Vec<Skip> {
        let z_lip = self.z_lip();
        let seam_y = DEV_BOT - self.frame_cy();
        let (cx, lip_x) = (self.frame_cx, self.cap_lip_x());
        vec![
            Skip::new(
                "The cap's back, the screws' seats and the lip's underside are hidden once the \
                 cap is on",
                move |found, _| found.kind == Kind::Sharp && found.high < z_lip + 1e-3,
            ),
            Skip::new(
                "The cap's top edge and the ends of its lip meet the frame square, to close the \
                 seam",
                move |found, _| {
                    let lip_end = ((found.at.x - cx).abs() - lip_x).abs() < 1e-3;
                    found.kind == Kind::Sharp
                        && ((found.at.y - seam_y).abs() < 1e-3 || (lip_end && found.at.y > seam_y))
                },
            ),
        ]
    }

    /// What to say of the plate: its size, and whether the frame covers the
    /// next gang's opening.
    fn said(&self) -> String {
        let mut said = format!(
            "The wall plate and the frame the PaperS3 is in: {:.2} x {} mm, the frame {} mm out \
             from the wall",
            self.plate_x[1] - self.plate_x[0],
            self.plate_h,
            self.z_top,
        );
        let side: isize = if self.paper == 0 { 1 } else { -1 };
        let neighbor = self.paper.checked_add_signed(side);
        let opening = neighbor
            .and_then(|i| self.gangs.get(i))
            .and_then(|&gang| device(gang));
        if let Some((opening, _)) = opening {
            let edge = self.frame_cx + self.frame_x[usize::from(side > 0)];
            let reach = side as f64 * (edge - gang_x(self.paper));
            let most = GANG_PITCH - opening[0] / 2.0 - MIN_WEB;
            if reach > most {
                said += &format!(
                    ". WARNING: the frame covers the next opening by {:.2} mm",
                    reach - most
                );
            }
        }
        said
    }
}

/// One drawing of it.
struct Drawing<'a> {
    of: &'a Plate,
    draw: &'a Draw,
}

impl Drawing<'_> {
    fn block(&self, x: [f64; 2], y: [f64; 2], z: [f64; 2]) -> Result<Solid, Failed> {
        self.draw
            .block(dvec3(x[0], y[0], z[0]), dvec3(x[1], y[1], z[1]))
    }

    /// Upright at a point, d across, from z0.
    fn rod(&self, at: DVec2, d: f64, z0: f64, height: f64) -> Result<Solid, Failed> {
        self.draw.up(&Profile::circle(at, d / 2.0), z0, height)
    }

    /// Rounded corners, about a point, from z = 0 to t: its front edges
    /// chamfered, and lightly those on the bed.
    fn slab(&self, at: DVec2, w: f64, h: f64, t: f64) -> Result<Solid, Failed> {
        self.draw
            .up(&rrect(at, w, h, self.of.frame_r), 0.0, t)?
            .chamfer(EDGE_CHAMFER, |edge| level(edge, t))?
            .chamfer(SMALL_CHAMFER, |edge| level(edge, 0.0))
    }

    /// A hole of that shape from z0 up to z1, its mouth there chamfered: to
    /// cut. No further, as the frame may be over it.
    fn opening(&self, face: &Profile, z0: f64, z1: f64) -> Result<Solid, Failed> {
        let k = SMALL_CHAMFER;
        let wide = face.offset(k)?;
        let at = |profile: &Profile, z: f64| {
            profile.clone().on(Plane {
                origin: z * DVec3::Z,
                ..Plane::XY
            })
        };
        self.draw
            .loft(&[at(face, z0), at(face, z1 - k), at(&wide, z1)])
    }

    /// For an oval head screw at a point, its head flush with `top`: its
    /// shank, and its head's cone.
    fn countersink(&self, at: DVec2, top: f64) -> Result<[Solid; 2], Failed> {
        let t = (SCREW_HEAD_ANGLE / 2.0).to_radians().tan();
        let sink = (SCREW_HEAD_D - SCREW_D) / 2.0 / t;
        let section = |z: f64| {
            Profile::circle(at, SCREW_D / 2.0 + (z - (top - sink)) * t).on(Plane {
                origin: z * DVec3::Z,
                ..Plane::XY
            })
        };
        Ok([
            self.rod(at, SCREW_D, -1.0, top + 2.0)?,
            self.draw.loft(&[section(top - sink), section(top)])?,
        ])
    }

    fn screw_holes(&self, x: f64, spacing: f64) -> Result<Vec<Solid>, Failed> {
        let mut holes = Vec::new();
        for side in [-1.0, 1.0] {
            holes.extend(self.countersink(dvec2(x, side * spacing / 2.0), PLATE_T)?);
        }
        Ok(holes)
    }

    // The plate

    /// The frame, uncut, about the PaperS3.
    fn frame_body(&self) -> Result<Solid, Failed> {
        let of = self.of;
        let at = dvec2((of.frame_x[0] + of.frame_x[1]) / 2.0, of.frame_cy());
        self.slab(
            at,
            of.frame_x[1] - of.frame_x[0],
            of.frame_y[1] - of.frame_y[0],
            of.z_top,
        )
    }

    /// The cap's room: all of the frame below the PaperS3 and in front of
    /// the shelf at `z_back`.
    fn cap_zone(&self, dy: f64) -> Result<Solid, Failed> {
        let of = self.of;
        self.block(
            [of.frame_x[0] - 1.0, of.frame_x[1] + 1.0],
            [of.frame_y[0] - 1.0, DEV_BOT + dy],
            [of.z_back, of.z_top + 1.0],
        )
    }

    /// The frame's insides, about the PaperS3.
    fn frame_cuts(&self) -> Result<Vec<Solid>, Failed> {
        let of = self.of;
        let (p, chan_x, y0) = (&of.p, of.chan_x, of.frame_y[0]);
        let win_y1 = DEV_TOP - LIP_OVERLAP;
        let win_h = win_y1 - y0 + 2.0;
        let window = rrect(
            dvec2(0.0, win_y1 - win_h / 2.0),
            2.0 * of.lip_x,
            win_h,
            OPENING_R,
        );
        let mut cuts = vec![
            self.cap_zone(p.cap_clear)?,
            // The PaperS3 slides up this channel from the bottom.
            self.block(
                [-chan_x, chan_x],
                [y0 - 1.0, DEV_TOP + p.clear_end],
                [of.z_back, of.z_chan],
            )?,
            // The window between the lips, open at the bottom, where the
            // cap's face is.
            self.opening(&window, of.z_chan - 1.0, of.z_top)?,
            // Cable space behind the PaperS3, inside the ledges it rests on.
            self.block(
                [-chan_x + PAD_W, chan_x - PAD_W],
                [DEV_BOT + PAD_W, DEV_TOP - PAD_W],
                [PLATE_T, of.z_back],
            )?,
            // The plug's pocket, and a slot from it through the top ledge
            // into the cable space.
            self.block(
                [
                    USB_X - PLUG_W / 2.0 - PLUG_CLEAR,
                    USB_X + PLUG_W / 2.0 + PLUG_CLEAR,
                ],
                [DEV_TOP - PAD_W, of.pocket_y1],
                [PLATE_T, of.z_chan],
            )?,
            // The groove the power button slides up.
            self.block(
                [-chan_x - BTN_GROOVE, -chan_x],
                [y0 - 1.0, BTN_Y + BTN_LEN / 2.0 + 1.0],
                [of.z_back + BTN_Z[0] - 0.5, of.z_back + BTN_Z[1] + 0.5],
            )?,
        ];
        // Heat-set inserts in the shelf behind the cap.
        for side in [-1.0, 1.0] {
            let hole = Profile::circle(dvec2(side * CAP_SCREW_X, CAP_CY), INSERT_D / 2.0);
            cuts.push(self.opening(&hole, of.z_back - INSERT_L - 0.5, of.z_back)?);
        }
        Ok(cuts)
    }

    fn plate(&self) -> Result<Solid, Failed> {
        let of = self.of;
        let on_frame = of.on_frame();
        let middle = dvec2((of.plate_x[0] + of.plate_x[1]) / 2.0, 0.0);
        let body = self
            .slab(middle, of.plate_x[1] - of.plate_x[0], of.plate_h, PLATE_T)?
            .fuse(&self.frame_body()?.placed(&on_frame)?)?;
        let mut cuts = Vec::new();
        for (i, &gang) in of.gangs.iter().enumerate() {
            if let Some(([w, h], spacing)) = device(gang) {
                let at = dvec2(gang_x(i), 0.0);
                cuts.push(self.opening(&rrect(at, w, h, OPENING_R), -1.0, PLATE_T)?);
                cuts.extend(self.screw_holes(at.x, spacing)?);
            }
        }
        // The outlet under the PaperS3 is a rocker-style device, and the
        // frame's walls and ledges stand clear of its face.
        let outlet = dvec2(gang_x(of.paper), 0.0);
        let [w, h] = ROCKER_OPENING;
        cuts.push(self.draw.up(
            &rrect(outlet, w, h, OPENING_R),
            -1.0,
            of.p.outlet_face_z + of.p.clear_depth + 1.0,
        )?);
        cuts.extend(self.screw_holes(outlet.x, ROCKER_SCREW_SPACING)?);
        for cut in self.frame_cuts()? {
            cuts.push(cut.placed(&on_frame)?);
        }
        body.cut_all(&cuts)
    }

    // The cap

    /// About the PaperS3, as it's put on: holding up the PaperS3's bottom
    /// edge, over the ends of the frame's side walls, on the shelf at
    /// `z_back`.
    fn cap(&self) -> Result<Solid, Failed> {
        let of = self.of;
        let cx = of.cap_lip_x();
        // A lip over the bottom bezel, between the frame's.
        let lip = self.block(
            [-cx, cx],
            [DEV_BOT - 1.0, DEV_BOT + LIP_OVERLAP],
            [of.z_lip(), of.z_top],
        )?;
        // The lip's front edge gets the same chamfer as the frame's window,
        // which the lip closes at the bottom.
        let lip = lip.chamfer(SMALL_CHAMFER, |edge| {
            level(edge, of.z_top) && edge.middle.y > DEV_BOT + LIP_OVERLAP - 1e-6
        })?;
        let mut holes = Vec::new();
        for side in [-1.0, 1.0] {
            let at = dvec2(side * CAP_SCREW_X, CAP_CY);
            holes.push(self.rod(at, M3_CLEAR_D, of.z_back - 1.0, of.z_top - of.z_back + 2.0)?);
            let head = Profile::circle(at, M3_HEAD_D / 2.0);
            holes.push(self.opening(&head, of.z_top - M3_HEAD_H, of.z_top)?);
        }
        self.frame_body()?
            .common(&self.cap_zone(0.0)?)?
            .fuse(&lip)?
            .cut_all(&holes)
    }

    // For reference

    /// M3 x 10 socket head screws.
    fn cap_screws(&self) -> Result<Solid, Failed> {
        let seat = self.of.z_top - M3_HEAD_H;
        let mut parts = Vec::new();
        for side in [-1.0, 1.0] {
            let at = dvec2(side * CAP_SCREW_X, CAP_CY);
            // The shank on up into the head, which it's one with.
            let shank = self.rod(at, 3.0, seat - 10.0, 11.0)?;
            parts.push(shank.fuse(&self.rod(at, 5.5, seat, 3.0)?)?);
        }
        self.draw.fuse(&parts)
    }

    fn papers3(&self) -> Result<Solid, Failed> {
        let z_back = self.of.z_back;
        let body = self
            .draw
            .up(&rrect(DVec2::ZERO, DEV_W, DEV_H, DEV_R), z_back, DEV_T)?;
        let button = self.block(
            [-DEV_W / 2.0 - BTN_PROUD, -DEV_W / 2.0 + 1.0],
            [BTN_Y - BTN_LEN / 2.0, BTN_Y + BTN_LEN / 2.0],
            [z_back + BTN_Z[0], z_back + BTN_Z[1]],
        )?;
        body.fuse(&button)
    }

    /// The plug end of the ribbon, in the middle of the PaperS3's
    /// thickness.
    fn plug(&self) -> Result<Solid, Failed> {
        let z = self.of.z_back + DEV_T / 2.0;
        self.block(
            [USB_X - PLUG_W / 2.0, USB_X + PLUG_W / 2.0],
            [DEV_TOP, DEV_TOP + PLUG_H],
            [z - 3.5, z + 3.5],
        )
    }

    fn outlet_face(&self) -> Result<Solid, Failed> {
        let [w, h] = ROCKER_OPENING;
        let at = dvec2(gang_x(self.of.paper), 0.0);
        self.draw.up(
            &rrect(at, w - 0.6, h - 0.6, OPENING_R),
            0.0,
            self.of.p.outlet_face_z,
        )
    }

    /// What's on the wall with it: the PaperS3, its plug, the cap's screws,
    /// and the outlet beside it.
    fn bought(&self) -> Result<Vec<Piece>, Failed> {
        let on_frame = self.of.on_frame();
        let piece = |solid: Solid, name: &str, color: &str, at: Placement| {
            Piece::builder()
                .solid(solid)
                .name(name)
                .color(color)
                .at(at)
                .build()
        };
        Ok(vec![
            piece(self.papers3()?, "PaperS3", "dimgray", on_frame),
            piece(self.plug()?, "plug", "orange", on_frame),
            piece(self.cap_screws()?, "screws", "silver", on_frame),
            piece(self.outlet_face()?, "outlet", "ivory", Placement::IDENTITY),
        ])
    }
}

fn object(
    name: &str,
    description: String,
    skip_audit: Vec<Skip>,
    draw: Box<crate::DrawFn>,
) -> Object {
    Object {
        name: name.into(),
        description,
        draw,
        count: 1,
        settings: OrcaSettings::default(),
        tuning: Vec::new(),
        skip_audit,
    }
}

pub struct PaperS3Wallplate;

impl Project for PaperS3Wallplate {
    type Params = Params;

    fn name(&self) -> &'static str {
        "paper-s3-wallplate"
    }

    fn description(&self) -> &'static str {
        "A wall plate that holds an M5Stack PaperS3 over a USB outlet"
    }

    fn design(&self, params: &Params, _printer: &Printer) -> Result<Design, Invalid> {
        let of = Rc::new(Plate::new(params)?);
        let said = of.said();
        let (plate, cap, shown) = (of.clone(), of.clone(), of);
        Ok(Design {
            objects: vec![
                // Back down, as it is on the wall.
                object(
                    "plate",
                    said,
                    plate.plate_skips(),
                    Box::new(move |draw| {
                        let solid = Drawing { of: &plate, draw }.plate()?;
                        Ok(vec![Piece::builder().solid(solid).name("plate").build()])
                    }),
                ),
                // Face down.
                object(
                    "cap",
                    "Goes on under the PaperS3, held by two M3 screws".into(),
                    cap.cap_skips(),
                    Box::new(move |draw| {
                        let face_down = Placement::moved(cap.z_top * DVec3::Z)
                            * Placement::turned(DVec3::X, 180.0);
                        let middle = Placement::moved(dvec3(
                            -(cap.frame_x[0] + cap.frame_x[1]) / 2.0,
                            -CAP_CY,
                            0.0,
                        ));
                        let piece = Piece::builder()
                            .solid(Drawing { of: &cap, draw }.cap()?)
                            .name("cap")
                            .at(cap.on_frame())
                            .place(face_down * middle)
                            .build();
                        Ok(vec![piece])
                    }),
                ),
            ],
            views: vec![View {
                name: "assembly".into(),
                description: "On the wall, holding the PaperS3".into(),
                uses: vec!["plate".into(), "cap".into()],
                arrange: Box::new(move |draw, objects| {
                    let mut pieces = objects["plate"].clone();
                    pieces.extend(objects["cap"].iter().cloned());
                    pieces.extend(Drawing { of: &shown, draw }.bought()?);
                    Ok(pieces)
                }),
            }],
            plates: vec![vec!["plate".into(), "cap".into()]],
            ..Design::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn design(params: Value) -> Result<Design, Invalid> {
        crate::DynProject::design(&PaperS3Wallplate, &params, &Printer::u1())
    }

    #[test]
    fn gangs_are_checked_and_a_covered_opening_is_said() {
        for gangs in ["RR", "PP", "RPR", "PX"] {
            let wrong = design(json!({ "gangs": gangs })).err().unwrap();
            assert_eq!(wrong.field, "gangs", "{gangs}");
        }
        let plain = design(Value::Null).unwrap();
        assert!(!plain.objects[0].description.contains("WARNING"));
        // On the right, the frame reaches left, over the rocker's opening.
        let covered = design(json!({"gangs": "RP"})).unwrap();
        let said = &covered.objects[0].description;
        assert!(
            said.contains("115.90 x 139.5 mm") && said.ends_with("opening by 23.66 mm"),
            "{said}"
        );
    }
}
