//! What is seen: the pieces, how they are taken apart, and what of them is
//! picked, cut away and measured.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use glam::{DAffine3, DMat4, DQuat, DVec2, DVec3, Vec3};
use transform_gizmo::math::{Pos2, Transform};
use transform_gizmo::{
    EnumSet, Gizmo, GizmoConfig, GizmoInteraction, GizmoMode, GizmoVisuals, Rect, mint,
};

use crate::geometry::{Between, Row, between};
use crate::{Camera, Edge, ISO, Pick};

/// The color of a piece that has none of its own.
const PLAIN: [f64; 3] = [0.8, 0.8, 0.78];
/// How far a pointer may move and still have clicked, in pixels.
const STILL: f64 = 4.0;

/// One piece, to show.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub name: String,
    /// Its group in the list of pieces.
    pub parent: String,
    pub color: Option<[f64; 3]>,
    pub opacity: f32,
    /// Three numbers a corner, three corners a triangle.
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    /// Which smooth face each triangle is of.
    pub faces: Vec<u32>,
    /// The ends of each line where the surface turns sharply.
    pub creases: Vec<f32>,
    pub edges: Vec<Edge>,
    /// Where it goes, from where it is drawn.
    pub at: DAffine3,
}

/// A shape in the view, where a person may have moved it.
pub struct Piece {
    /// No other piece has had this number, so that a renderer can tell which
    /// pieces it knows.
    pub id: u64,
    pub shape: Shape,
    pub color: [f64; 3],
    pub hidden: bool,
    /// The corners of the box it is in before anything moves it.
    pub bounds: [DVec3; 2],
    /// What a person did to it.
    pub moved: DAffine3,
    /// How far it is from its place because the view is exploded.
    offset: DVec3,
}

pub type Bounds = Option<[DVec3; 2]>;

fn around(points: impl IntoIterator<Item = DVec3>) -> Bounds {
    points.into_iter().fold(None, |bounds, p| {
        let [low, high] = bounds.unwrap_or([p, p]);
        Some([low.min(p), high.max(p)])
    })
}

impl Piece {
    fn new(id: u64, shape: Shape) -> Self {
        let corners = shape.positions.as_chunks::<3>().0.iter();
        let corners = corners.map(|p| shape.at.transform_point3(Vec3::from_slice(p).as_dvec3()));
        Self {
            id,
            bounds: around(corners).unwrap_or_default(),
            color: shape.color.unwrap_or(PLAIN),
            hidden: false,
            moved: DAffine3::IDENTITY,
            offset: DVec3::ZERO,
            shape,
        }
    }

    /// Its middle, before anything moves it.
    pub fn home(&self) -> DVec3 {
        self.bounds[0].midpoint(self.bounds[1])
    }

    /// From where it is drawn to where it is seen.
    pub fn world(&self) -> DAffine3 {
        DAffine3::from_translation(self.offset) * self.moved * self.shape.at
    }

    pub fn is_home(&self) -> bool {
        self.moved.abs_diff_eq(DAffine3::IDENTITY, 1e-9)
    }

    /// The box it is in as it is seen.
    pub fn seen(&self) -> [DVec3; 2] {
        if self.is_home() {
            return self.bounds.map(|corner| corner + self.offset);
        }
        let [low, high] = self.bounds;
        let corners = (0..8).map(|i| {
            let side = |bit: u32, low: f64, high: f64| if i >> bit & 1 == 0 { low } else { high };
            let corner = DVec3::new(
                side(0, low.x, high.x),
                side(1, low.y, high.y),
                side(2, low.z, high.z),
            );
            self.offset + self.moved.transform_point3(corner)
        });
        around(corners).unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Move,
    Turn,
    Measure,
}

/// A plane that cuts the pieces, to see inside them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    pub on: bool,
    /// The axis it is square to: 0 for x, 1 for y, 2 for z.
    pub axis: usize,
    /// How far along that axis it is, of the pieces' extent: from 0 to 1.
    pub at: f64,
    /// Whether what is lower on the axis goes, rather than what is higher.
    pub flip: bool,
}

/// How the pieces are looked at, to come back to after the page reloads.
pub type Look = [f64; 6];

/// What the pointers that are down are doing.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Doing {
    Nothing,
    Turning,
    Sliding,
    /// Dragging the handles that move or turn pieces.
    Handle,
}

/// The pieces that the handles move, as they were when it started.
struct Held {
    handles: DAffine3,
    pieces: Vec<(usize, DAffine3)>,
}

pub struct Viewer {
    /// The view's size in pixels of the page's, not the screen's.
    pub size: DVec2,
    pub camera: Camera,
    pub(crate) pieces: Vec<Piece>,
    pub(crate) selected: BTreeSet<usize>,
    tool: Tool,
    exploded: f64,
    section: Section,
    pub(crate) hovered: Option<Pick>,
    pub(crate) picks: Vec<Pick>,
    found: Option<Between>,
    gizmo: Gizmo,
    /// Where the handles are, while there are any.
    handles: Option<DAffine3>,
    held: Option<Held>,
    doing: Doing,
    /// Where each pointer that is down is.
    pointers: BTreeMap<i32, DVec2>,
    /// Where the only pointer went down, until it moves away from there.
    pressed: Option<DVec2>,
    made: u64,
}

impl Default for Viewer {
    fn default() -> Self {
        Self {
            size: DVec2::new(1.0, 1.0),
            camera: Camera::new(DVec3::ZERO, ISO, 100.0),
            pieces: Vec::new(),
            selected: BTreeSet::new(),
            tool: Tool::Select,
            exploded: 0.0,
            section: Section {
                on: false,
                axis: 0,
                at: 0.5,
                flip: false,
            },
            hovered: None,
            picks: Vec::new(),
            found: None,
            gizmo: Gizmo::default(),
            handles: None,
            held: None,
            doing: Doing::Nothing,
            pointers: BTreeMap::new(),
            pressed: None,
            made: 0,
        }
    }
}

/// What a piece is known by from one drawing to the next: pieces may share a
/// name, so it goes with how many came before.
fn keys(pieces: &[Piece]) -> Vec<(String, String, usize)> {
    let mut seen: HashMap<(&str, &str), usize> = HashMap::new();
    pieces
        .iter()
        .map(|piece| {
            let (parent, name) = (&piece.shape.parent, &piece.shape.name);
            let before = seen.entry((parent, name)).or_default();
            *before += 1;
            (parent.clone(), name.clone(), *before)
        })
        .collect()
}

impl Viewer {
    /// Shows other shapes. If `keep` is set they are the same thing drawn
    /// again, so what a person moved, hid or picked stays so, by its name.
    pub fn show(&mut self, shapes: Vec<Shape>, keep: bool) {
        let old = keys(&self.pieces);
        let picked: Vec<bool> = (0..old.len()).map(|i| self.selected.contains(&i)).collect();
        let before: HashMap<_, _> = old
            .into_iter()
            .zip(std::mem::take(&mut self.pieces))
            .zip(picked)
            .map(|((key, piece), picked)| (key, (piece, picked)))
            .collect();
        for shape in shapes {
            self.made += 1;
            self.pieces.push(Piece::new(self.made, shape));
        }
        self.selected.clear();
        if keep {
            for (i, key) in keys(&self.pieces).iter().enumerate() {
                let Some((was, picked)) = before.get(key) else {
                    continue;
                };
                let piece = &mut self.pieces[i];
                piece.hidden = was.hidden;
                if !was.is_home() {
                    // It turned about its middle, which may have moved.
                    let by = was.moved.transform_point3(was.home()) - was.home();
                    let turn = was.moved.matrix3;
                    let home = piece.home();
                    piece.moved = DAffine3 {
                        matrix3: turn,
                        translation: home + by - turn * home,
                    };
                }
                if *picked {
                    self.selected.insert(i);
                }
            }
        }
        self.measure(Vec::new());
        self.explode(self.exploded);
        if !keep {
            self.fit(None, false);
        }
    }

    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    pub fn is_selected(&self, piece: usize) -> bool {
        self.selected.contains(&piece)
    }

    pub fn has_selected(&self) -> bool {
        !self.selected.is_empty()
    }

    pub(crate) fn shown(&self) -> impl Iterator<Item = (usize, &Piece)> {
        self.pieces.iter().enumerate().filter(|(_, p)| !p.hidden)
    }

    /// The box around the pieces shown, or around those selected.
    fn bounds(&self, selected: bool) -> Bounds {
        let pieces = self.shown();
        let pieces = pieces.filter(|(i, _)| !selected || self.selected.contains(i));
        around(pieces.flat_map(|(_, piece)| piece.seen()))
    }

    /// Fits what is shown in the view, or what is selected of it: as seen
    /// from a direction, if there is one.
    pub fn fit(&mut self, from: Option<DVec3>, selected: bool) {
        let bounds = match selected && !self.selected.is_empty() {
            true => self.bounds(true),
            false => self.bounds(false),
        };
        let Some([low, high]) = bounds else { return };
        let from = from.unwrap_or_else(|| self.camera.back());
        self.look(low.midpoint(high), from, low.distance(high) / 2.0);
    }

    /// Looks at a point from a direction, with this much around it in view.
    pub fn look(&mut self, at: DVec3, from: DVec3, reach: f64) {
        let half = 1.05 * reach.max(1e-3) * (self.size.y / self.size.x).max(1.0);
        self.camera = Camera::new(at, from, half);
    }

    pub fn looking(&self) -> Look {
        let Camera {
            target,
            yaw,
            pitch,
            half,
        } = self.camera;
        [target.x, target.y, target.z, yaw, pitch, half]
    }

    pub fn look_as(&mut self, [x, y, z, yaw, pitch, half]: Look) {
        self.camera = Camera {
            target: DVec3::new(x, y, z),
            yaw,
            pitch,
            half,
        };
    }

    /// How far the eye is from the target, and that again is how deep the
    /// view goes: past every piece either way.
    pub(crate) fn far(&self) -> f64 {
        let reach = |corner: &DVec3| corner.distance(self.camera.target);
        let corners = self.pieces.iter().flat_map(Piece::seen);
        let far = corners.map(|corner| reach(&corner)).fold(0.0, f64::max);
        // A box's other corners may be farther away than these two.
        2.0 * far + 10.0
    }

    // Taking it apart.

    pub fn exploded(&self) -> f64 {
        self.exploded
    }

    /// Moves each piece away from the middle, by this many times how far it
    /// is from there.
    pub fn explode(&mut self, by: f64) {
        self.exploded = by;
        let all = around(self.pieces.iter().flat_map(|piece| piece.bounds));
        let middle = all.map_or(DVec3::ZERO, |[low, high]| low.midpoint(high));
        for piece in &mut self.pieces {
            piece.offset = (piece.home() - middle) * by;
        }
        self.place_handles();
    }

    pub fn hide(&mut self, pieces: &[usize], hidden: bool) {
        for &i in pieces {
            self.pieces[i].hidden = hidden;
            if hidden {
                self.selected.remove(&i);
            }
        }
        self.place_handles();
    }

    pub fn show_all(&mut self) {
        self.pieces
            .iter_mut()
            .for_each(|piece| piece.hidden = false);
    }

    pub fn hide_selected(&mut self) {
        let selected: Vec<usize> = self.selected.iter().copied().collect();
        self.hide(&selected, true);
    }

    /// Shows only these.
    pub fn alone(&mut self, pieces: &[usize]) {
        for (i, piece) in self.pieces.iter_mut().enumerate() {
            piece.hidden = !pieces.contains(&i);
        }
        self.selected.retain(|i| pieces.contains(i));
        self.place_handles();
        self.fit(None, false);
    }

    /// Selects these, or adds them to what is.
    pub fn select(&mut self, pieces: &[usize], add: bool) {
        if !add {
            self.selected.clear();
        }
        self.selected.extend(pieces);
        self.place_handles();
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    pub fn use_tool(&mut self, tool: Tool) {
        self.tool = tool;
        if tool != Tool::Measure {
            self.measure(Vec::new());
        }
        self.hovered = None;
        self.place_handles();
    }

    /// Puts every piece back where it goes.
    pub fn reset(&mut self) {
        for piece in &mut self.pieces {
            piece.moved = DAffine3::IDENTITY;
        }
        self.place_handles();
    }

    // The handles.

    fn place_handles(&mut self) {
        let moving = matches!(self.tool, Tool::Move | Tool::Turn) && !self.selected.is_empty();
        self.handles = match moving {
            true => self
                .bounds(true)
                .map(|[low, high]| DAffine3::from_translation(low.midpoint(high))),
            false => None,
        };
        self.held = None;
        self.gizmo = Gizmo::default();
        self.point_handles(None, false, false);
    }

    #[cfg(test)]
    pub(crate) fn held_handles(&self) -> bool {
        self.held.is_some()
    }

    /// Tells the handles where the pointer is, and moves what they hold.
    /// Returns whether the pointer is on them.
    fn point_handles(&mut self, at: Option<DVec2>, started: bool, dragging: bool) -> bool {
        let Some(handles) = self.handles else {
            return false;
        };
        let modes: EnumSet<GizmoMode> = match self.tool {
            Tool::Turn => GizmoMode::RotateX | GizmoMode::RotateY | GizmoMode::RotateZ,
            _ => {
                GizmoMode::TranslateX
                    | GizmoMode::TranslateY
                    | GizmoMode::TranslateZ
                    | GizmoMode::TranslateXY
                    | GizmoMode::TranslateXZ
                    | GizmoMode::TranslateYZ
            }
        };
        let rows = |m: DMat4| mint::RowMatrix4::from(m.transpose().to_cols_array_2d());
        let far = self.far();
        self.gizmo.update_config(GizmoConfig {
            view_matrix: rows(self.camera.view(far)),
            projection_matrix: rows(self.camera.projection(self.size, far)),
            viewport: Rect::from_min_max(
                Pos2::ZERO,
                Pos2::new(self.size.x as f32, self.size.y as f32),
            ),
            modes,
            visuals: GizmoVisuals {
                stroke_width: 5.0,
                gizmo_size: 85.0,
                ..GizmoVisuals::default()
            },
            ..GizmoConfig::default()
        });
        let turn = DQuat::from_mat3(&handles.matrix3);
        let target = Transform {
            scale: DVec3::ONE.to_array().into(),
            rotation: turn.to_array().into(),
            translation: handles.translation.to_array().into(),
        };
        let away = DVec2::splat(-1e4);
        let cursor = at.unwrap_or(away);
        let done = self.gizmo.update(
            GizmoInteraction {
                cursor_pos: (cursor.x as f32, cursor.y as f32),
                hovered: at.is_some(),
                drag_started: started,
                dragging,
            },
            &[target],
        );
        if let Some((_, to)) = done
            && let Some(to) = to.first()
        {
            let turn = DQuat::from_array(to.rotation.into()).normalize();
            let to =
                DAffine3::from_rotation_translation(turn, DVec3::from_array(to.translation.into()));
            self.drag_to(to);
        }
        self.gizmo.is_focused()
    }

    /// Moves what is held along with the handles.
    fn drag_to(&mut self, to: DAffine3) {
        self.handles = Some(to);
        let Some(held) = &self.held else { return };
        let by = to * held.handles.inverse();
        for &(i, was) in &held.pieces {
            let piece = &mut self.pieces[i];
            // The handles are among the pieces as they are seen, exploded.
            let out = DAffine3::from_translation(piece.offset);
            piece.moved = out.inverse() * by * out * was;
        }
    }

    /// What to draw of the handles: triangles, each corner a pixel and a
    /// color.
    pub(crate) fn handles(&self) -> Vec<([f32; 2], [f32; 4])> {
        if self.handles.is_none() {
            return Vec::new();
        }
        let made = self.gizmo.draw();
        // Its colors are linear, and already multiplied by their opacity.
        let shown = |[r, g, b, a]: [f32; 4]| {
            let one = |part: f32| (part / a.max(1e-3)).min(1.0).powf(1.0 / 2.2);
            [one(r), one(g), one(b), a]
        };
        let corner = |&i: &u32| (made.vertices[i as usize], shown(made.colors[i as usize]));
        made.indices.iter().map(corner).collect()
    }

    /// The middle of the handles, in pixels.
    pub fn handles_at(&self) -> Option<DVec2> {
        let at = self.handles?.translation;
        Some(self.camera.pixel_of(at, self.size))
    }

    /// What was done to the first piece that is selected, to show.
    pub fn moved(&self) -> Option<(&str, DVec3, f64)> {
        let piece = &self.pieces[*self.selected.first()?];
        let by = piece.moved.transform_point3(piece.home()) - piece.home();
        let (_, turn) = DQuat::from_mat3(&piece.moved.matrix3).to_axis_angle();
        (!piece.is_home()).then(|| (piece.shape.name.as_str(), by, turn.to_degrees()))
    }

    // Cutting through it.

    pub fn section(&self) -> Section {
        self.section
    }

    pub fn set_section(&mut self, section: Section) {
        let before = self.section;
        self.section = section;
        if section.on && (!before.on || section.axis != before.axis) {
            // What goes is what is nearer the eye, so that the cut shows.
            self.section.flip = self.camera.back()[section.axis] < 0.0;
        }
    }

    /// The least and the most that the section can be at.
    pub fn section_range(&self) -> [f64; 2] {
        let axis = self.section.axis;
        self.bounds(false)
            .map_or([0.0; 2], |[low, high]| [low[axis], high[axis]])
    }

    /// Where the section is along its axis, in mm.
    pub fn section_at(&self) -> f64 {
        let [low, high] = self.section_range();
        low + self.section.at * (high - low)
    }

    /// The section's plane, as its normal and a distance: a point stays if
    /// its place along the normal, and the distance added, is not negative.
    pub(crate) fn plane(&self) -> Option<(DVec3, f64)> {
        self.section.on.then(|| {
            let sign = if self.section.flip { 1.0 } else { -1.0 };
            let mut normal = DVec3::ZERO;
            normal[self.section.axis] = sign;
            // Just off its place, so that it isn't in a face of the pieces.
            (normal, -sign * (self.section_at() + 1.7e-4))
        })
    }

    // Measuring.

    pub fn measure(&mut self, picks: Vec<Pick>) {
        self.found = match &picks[..] {
            [a, b] => Some(between(a, b)),
            _ => None,
        };
        self.picks = picks;
    }

    /// What was measured, to show.
    pub fn measured(&self) -> Vec<Row> {
        match (&self.found, self.picks.first()) {
            (Some(found), _) => found.rows.clone(),
            (None, Some(pick)) => pick.rows(),
            (None, None) => Vec::new(),
        }
    }

    pub(crate) fn found(&self) -> Option<[DVec3; 2]> {
        self.found.as_ref().map(|found| found.ends)
    }

    /// The distance measured, and the pixel to show it at.
    pub fn label(&self) -> Option<(String, DVec2)> {
        let found = self.found.as_ref()?;
        let [from, to] = found.ends;
        let at = self.camera.pixel_of(from.midpoint(to), self.size);
        Some((found.rows[0].1.clone(), at))
    }

    // Pointing at it.

    /// A pointer went down. One slides the view if `slide` is set, and turns
    /// it otherwise; two of them slide and zoom it.
    pub fn press(&mut self, id: i32, at: DVec2, slide: bool) {
        self.pointers.insert(id, at);
        self.hovered = None;
        if self.pointers.len() > 1 {
            self.let_go();
            self.pressed = None;
            self.doing = Doing::Sliding;
            return;
        }
        self.pressed = Some(at);
        self.doing = if !slide && self.grab(at) {
            Doing::Handle
        } else if slide {
            Doing::Sliding
        } else {
            Doing::Turning
        };
    }

    /// Takes hold of the handles, if the pointer is on them.
    fn grab(&mut self, at: DVec2) -> bool {
        if !self.point_handles(Some(at), true, true) {
            return false;
        }
        let Some(handles) = self.handles else {
            return false;
        };
        let pieces = self.selected.iter().map(|&i| (i, self.pieces[i].moved));
        self.held = Some(Held {
            handles,
            pieces: pieces.collect(),
        });
        true
    }

    fn let_go(&mut self) {
        if self.doing == Doing::Handle {
            self.point_handles(None, false, false);
            self.held = None;
        }
    }

    /// Whether a pointer that moves there changes anything.
    pub fn follows(&self) -> bool {
        !self.pointers.is_empty() || self.handles.is_some() || self.tool == Tool::Measure
    }

    /// A pointer moved, down or not.
    pub fn motion(&mut self, id: i32, at: DVec2) {
        if self.pointers.is_empty() {
            if self.tool == Tool::Measure {
                self.hovered = self.pick_at(at);
            } else {
                self.point_handles(Some(at), false, false);
            }
            return;
        }
        let Some(&before) = self.pointers.get(&id) else {
            return;
        };
        let other = self.pointers.iter().find(|(other, _)| **other != id);
        if let Some((_, &other)) = other {
            let (was, is) = (before.distance(other), at.distance(other));
            if was > 1.0 && is > 1.0 {
                self.camera.zoom(was / is, at.midpoint(other), self.size);
            }
            self.camera.slide((at - before) / 2.0, self.size);
        } else {
            if self.pressed.is_some_and(|down| down.distance(at) >= STILL) {
                self.pressed = None;
            }
            match self.doing {
                Doing::Handle => {
                    self.point_handles(Some(at), false, true);
                }
                Doing::Turning => self.camera.turn(at - before, self.size),
                Doing::Sliding => self.camera.slide(at - before, self.size),
                Doing::Nothing => {}
            }
        }
        self.pointers.insert(id, at);
        if self.doing != Doing::Handle {
            self.point_handles(None, false, false);
        }
    }

    /// A pointer went up, or was taken away. One that hadn't moved clicked
    /// there, and with `add` it adds to what is selected.
    pub fn release(&mut self, id: i32, add: bool, click: bool) {
        let at = self.pointers.remove(&id);
        let still = self.pressed.take().and(at).filter(|_| click);
        let handle = self.doing == Doing::Handle;
        self.let_go();
        self.doing = match self.pointers.is_empty() {
            true => Doing::Nothing,
            false => Doing::Turning,
        };
        if let Some(at) = still
            && !handle
        {
            self.click(at, add);
        }
    }

    pub fn leave(&mut self) {
        self.hovered = None;
        if self.pointers.is_empty() {
            self.point_handles(None, false, false);
        }
    }

    /// Shows this many times as much, around a pixel.
    pub fn zoom(&mut self, by: f64, at: DVec2) {
        self.camera.zoom(by, at, self.size);
        self.point_handles(None, false, false);
    }

    fn click(&mut self, at: DVec2, add: bool) {
        if self.tool == Tool::Measure {
            let picks = match (self.pick_at(at), &self.picks[..]) {
                (None, _) => Vec::new(),
                (Some(pick), [first]) => vec![first.clone(), pick],
                (Some(pick), _) => vec![pick],
            };
            self.measure(picks);
            return;
        }
        match self.under(at).map(|hit| hit.piece) {
            Some(piece) if add && self.selected.contains(&piece) => {
                self.selected.remove(&piece);
                self.place_handles();
            }
            Some(piece) => self.select(&[piece], add),
            None if add => {}
            None => self.select(&[], false),
        }
    }

    /// Fits the piece at a pixel in the view.
    pub fn double(&mut self, at: DVec2) {
        if self.tool == Tool::Measure {
            return;
        }
        if let Some(hit) = self.under(at) {
            let [low, high] = self.pieces[hit.piece].seen();
            let from = self.camera.back();
            self.look(low.midpoint(high), from, low.distance(high) / 2.0);
        }
    }
}
