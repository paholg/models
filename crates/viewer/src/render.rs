//! Draws a [`Viewer`] with WebGL.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use bytemuck::cast_slice;
use glam::{DAffine3, DMat4, DVec2, DVec3, Vec3};
use glow::{Buffer, Context, HasContext, Program, UniformLocation, VertexArray};

use crate::view::Piece;
use crate::{Pick, PickKind, Viewer};

const VERTEX: &str = r"#version 300 es
layout(location = 0) in vec3 position;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec4 color;
uniform mat4 seen;
uniform mat4 world;
out vec3 at;
out vec3 facing;
out vec4 own;
void main() {
  vec4 place = world * vec4(position, 1.0);
  at = place.xyz;
  facing = mat3(world) * normal;
  own = color;
  gl_Position = seen * place;
  gl_PointSize = 9.0;
}";

const FRAGMENT: &str = r"#version 300 es
precision highp float;
in vec3 at;
in vec3 facing;
in vec4 own;
out vec4 drawn;
uniform vec4 paint;
// The section's: what is on the other side of it isn't drawn.
uniform vec4 plane;
uniform vec3 light;
uniform bool lit;
void main() {
  if (dot(plane.xyz, at) + plane.w < 0.0) discard;
  drawn = paint * own;
  if (lit) {
    vec3 n = normalize(facing);
    if (!gl_FrontFacing) n = -n;
    drawn.rgb *= 0.62 + 0.1 * n.z + 0.34 * max(dot(n, light), 0.0);
  }
}";

/// How much of the picks' blue a selected piece takes on.
const TINT: f64 = 0.45;
const PICKED: [f32; 3] = [0.18, 0.48, 1.0];
const HOVERED: [f32; 3] = [1.0, 0.55, 0.1];
const FOUND: [f32; 3] = [0.84, 0.2, 0.42];
/// No section: everything is on this side of it.
const EVERYTHING: (DVec3, f64) = (DVec3::ZERO, 1.0);

/// Triangles, lines or points on the graphics card.
struct Uploaded {
    array: VertexArray,
    buffers: Vec<Buffer>,
    count: i32,
}

/// Where the section cuts a piece, and what it was cut by.
struct Outline {
    of: (DAffine3, DVec3, f64),
    lines: Uploaded,
}

struct Known {
    mesh: Uploaded,
    creases: Uploaded,
    outline: Option<Outline>,
}

struct Uniforms {
    seen: Option<UniformLocation>,
    world: Option<UniformLocation>,
    paint: Option<UniformLocation>,
    plane: Option<UniformLocation>,
    light: Option<UniformLocation>,
    lit: Option<UniformLocation>,
}

pub struct Renderer {
    gl: Context,
    program: Program,
    uniforms: Uniforms,
    known: HashMap<u64, Known>,
    /// What is drawn once: positions, each with a color.
    scratch: Uploaded,
}

fn compiled(gl: &Context) -> Result<Program, String> {
    // SAFETY: these calls only pass names that this context made.
    unsafe {
        let program = gl.create_program()?;
        for (kind, source) in [
            (glow::VERTEX_SHADER, VERTEX),
            (glow::FRAGMENT_SHADER, FRAGMENT),
        ] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(program, shader);
        }
        gl.link_program(program);
        match gl.get_program_link_status(program) {
            true => Ok(program),
            false => Err(gl.get_program_info_log(program)),
        }
    }
}

/// Uploads attributes of three numbers to a corner: positions, and normals if
/// there are any.
fn upload(gl: &Context, attributes: &[&[f32]]) -> Result<Uploaded, String> {
    // SAFETY: as above.
    unsafe {
        let array = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(array));
        let mut buffers = Vec::new();
        for (slot, numbers) in (0..).zip(attributes) {
            let buffer = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, cast_slice(numbers), glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(slot);
            gl.vertex_attrib_pointer_f32(slot, 3, glow::FLOAT, false, 0, 0);
            buffers.push(buffer);
        }
        Ok(Uploaded {
            array,
            buffers,
            count: attributes
                .first()
                .map_or(0, |numbers| numbers.len() as i32 / 3),
        })
    }
}

fn forget(gl: &Context, uploaded: &Uploaded) {
    // SAFETY: as above.
    unsafe {
        gl.delete_vertex_array(uploaded.array);
        for &buffer in &uploaded.buffers {
            gl.delete_buffer(buffer);
        }
    }
}

/// The lines where a plane cuts a piece's triangles, where the piece is drawn.
fn outline(piece: &Piece, world: &DAffine3, (normal, by): (DVec3, f64)) -> Vec<f32> {
    // The plane, as the piece's own coordinates have it.
    let own = world.matrix3.transpose() * normal;
    let off = normal.dot(world.translation) + by;
    let mut lines = Vec::new();
    for triangle in piece.shape.positions.as_chunks::<9>().0 {
        let corners = [0, 3, 6].map(|i| Vec3::from_slice(&triangle[i..]).as_dvec3());
        let far = corners.map(|corner| own.dot(corner) + off);
        for i in 0..3 {
            let j = (i + 1) % 3;
            if (far[i] > 0.0) != (far[j] > 0.0) {
                let at = corners[i].lerp(corners[j], far[i] / (far[i] - far[j]));
                lines.extend(at.as_vec3().to_array());
            }
        }
    }
    lines
}

/// A color with the picks' mixed into it.
fn tinted(color: [f64; 3], selected: bool) -> [f32; 3] {
    let mix = if selected { TINT } else { 0.0 };
    let one = |i: usize| (color[i] * (1.0 - mix)) as f32 + PICKED[i] * mix as f32;
    [one(0), one(1), one(2)]
}

/// A point and a color: seven numbers.
fn corner(at: DVec3, [r, g, b]: [f32; 3], opacity: f32) -> [f32; 7] {
    let [x, y, z] = at.as_vec3().to_array();
    [x, y, z, r, g, b, opacity]
}

impl Renderer {
    /// Takes a WebGL 2 context that has a stencil buffer.
    pub fn new(gl: Context) -> Result<Self, String> {
        let program = compiled(&gl)?;
        // SAFETY: as above.
        unsafe {
            let find = |name| gl.get_uniform_location(program, name);
            let uniforms = Uniforms {
                seen: find("seen"),
                world: find("world"),
                paint: find("paint"),
                plane: find("plane"),
                light: find("light"),
                lit: find("lit"),
            };
            let array = gl.create_vertex_array()?;
            let buffer = gl.create_buffer()?;
            gl.bind_vertex_array(Some(array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            for (slot, size, from) in [(0, 3, 0), (2, 4, 12)] {
                gl.enable_vertex_attrib_array(slot);
                gl.vertex_attrib_pointer_f32(slot, size, glow::FLOAT, false, 28, from);
            }
            Ok(Self {
                program,
                uniforms,
                known: HashMap::new(),
                scratch: Uploaded {
                    array,
                    buffers: vec![buffer],
                    count: 0,
                },
                gl,
            })
        }
    }

    /// Uploads pieces that are new, and forgets those that are gone.
    fn learn(&mut self, viewer: &Viewer) -> Result<(), String> {
        let gl = &self.gl;
        self.known.retain(|id, known| {
            let stays = viewer.pieces.iter().any(|piece| piece.id == *id);
            if !stays {
                forget(gl, &known.mesh);
                forget(gl, &known.creases);
                if let Some(outline) = &known.outline {
                    forget(gl, &outline.lines);
                }
            }
            stays
        });
        let plane = viewer.plane();
        for piece in &viewer.pieces {
            if let Entry::Vacant(unknown) = self.known.entry(piece.id) {
                let shape = &piece.shape;
                let known = Known {
                    mesh: upload(gl, &[&shape.positions, &shape.normals])?,
                    creases: upload(gl, &[&shape.creases])?,
                    outline: None,
                };
                unknown.insert(known);
            }
            let (Some(known), Some(plane), false) =
                (self.known.get_mut(&piece.id), plane, piece.hidden)
            else {
                continue;
            };
            let world = piece.world();
            let of = (world, plane.0, plane.1);
            if known.outline.as_ref().is_none_or(|before| before.of != of) {
                if let Some(before) = &known.outline {
                    forget(gl, &before.lines);
                }
                let lines = upload(gl, &[&outline(piece, &world, plane)])?;
                known.outline = Some(Outline { of, lines });
            }
        }
        Ok(())
    }

    fn seen_by(&self, matrix: DMat4) {
        let matrix = matrix.as_mat4().to_cols_array();
        // SAFETY: as above.
        unsafe {
            let to = self.uniforms.seen.as_ref();
            self.gl.uniform_matrix_4_f32_slice(to, false, &matrix);
        }
    }

    fn placed(&self, world: DAffine3) {
        let matrix = DMat4::from(world).as_mat4().to_cols_array();
        // SAFETY: as above.
        unsafe {
            let to = self.uniforms.world.as_ref();
            self.gl.uniform_matrix_4_f32_slice(to, false, &matrix);
        }
    }

    fn painted(&self, [r, g, b]: [f32; 3], opacity: f32) {
        // SAFETY: as above.
        unsafe {
            let to = self.uniforms.paint.as_ref();
            self.gl.uniform_4_f32(to, r, g, b, opacity);
        }
    }

    fn cut_by(&self, (normal, by): (DVec3, f64)) {
        let [x, y, z] = normal.as_vec3().to_array();
        // SAFETY: as above.
        unsafe {
            let to = self.uniforms.plane.as_ref();
            self.gl.uniform_4_f32(to, x, y, z, by as f32);
        }
    }

    fn lit(&self, lit: bool) {
        // SAFETY: as above.
        unsafe {
            self.gl
                .uniform_1_i32(self.uniforms.lit.as_ref(), lit.into())
        };
    }

    fn draw_it(&self, kind: u32, what: &Uploaded) {
        // SAFETY: as above.
        unsafe {
            self.gl.bind_vertex_array(Some(what.array));
            self.gl.draw_arrays(kind, 0, what.count);
        }
    }

    /// Draws points that have their own colors, once.
    fn draw_once(&self, kind: u32, points: &[[f32; 7]]) {
        // SAFETY: as above.
        unsafe {
            self.gl.bind_vertex_array(Some(self.scratch.array));
            let buffer = self.scratch.buffers.first().copied();
            self.gl.bind_buffer(glow::ARRAY_BUFFER, buffer);
            let bytes = cast_slice(points);
            self.gl
                .buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            self.gl.draw_arrays(kind, 0, points.len() as i32);
        }
    }

    /// Draws the view, with this many of the screen's pixels to one of the
    /// page's. Its background is left clear, for the page's to show.
    pub fn draw(&mut self, viewer: &Viewer, scale: f64) -> Result<(), String> {
        self.learn(viewer)?;
        let gl = &self.gl;
        let size = viewer.size * scale;
        let far = viewer.far();
        let seen = viewer.camera.projection(viewer.size, far) * viewer.camera.view(far);
        let axes = viewer.camera.axes();
        let light = (axes * DVec3::new(-0.4, 0.55, 0.75)).normalize();
        let plane = viewer.plane().unwrap_or(EVERYTHING);
        // SAFETY: as above.
        unsafe {
            gl.viewport(0, 0, size.x as i32, size.y as i32);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear_stencil(0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT | glow::STENCIL_BUFFER_BIT);
            gl.use_program(Some(self.program));
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.enable(glow::BLEND);
            // The page takes colors as already multiplied by their opacity.
            gl.blend_func_separate(
                glow::SRC_ALPHA,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
            );
            // An attribute that a mesh doesn't have is white.
            gl.vertex_attrib_4_f32(2, 1.0, 1.0, 1.0, 1.0);
            let to = self.uniforms.light.as_ref();
            gl.uniform_3_f32(to, light.x as f32, light.y as f32, light.z as f32);
        }
        self.seen_by(seen);
        // What is seen through is drawn last, and the farthest of it first.
        let mut pieces: Vec<(usize, &Piece)> = viewer.shown().collect();
        let near = |piece: &Piece| piece.world().transform_point3(DVec3::ZERO).dot(axes.z_axis);
        pieces.sort_by(|(_, a), (_, b)| {
            let clear = |piece: &Piece| piece.shape.opacity < 1.0;
            let order = clear(a).cmp(&clear(b));
            match clear(a) && clear(b) {
                true => order.then(near(a).total_cmp(&near(b))),
                false => order,
            }
        });
        for &(i, piece) in &pieces {
            self.cut_by(plane);
            self.draw_piece(piece, viewer.selected.contains(&i));
        }
        if viewer.plane().is_some() {
            for &(i, piece) in &pieces {
                self.fill(piece, viewer.selected.contains(&i), plane, viewer);
            }
        }
        self.cut_by(EVERYTHING);
        self.placed(DAffine3::IDENTITY);
        self.painted([1.0; 3], 1.0);
        // SAFETY: as above.
        unsafe { gl.disable(glow::DEPTH_TEST) };
        if let Some(hovered) = &viewer.hovered {
            self.mark(hovered, HOVERED);
        }
        for pick in &viewer.picks {
            self.mark(pick, PICKED);
        }
        if let Some(ends) = viewer.found() {
            self.draw_once(glow::LINES, &ends.map(|end| corner(end, FOUND, 1.0)));
        }
        self.draw_handles(viewer);
        Ok(())
    }

    fn draw_piece(&self, piece: &Piece, selected: bool) {
        let Some(known) = self.known.get(&piece.id) else {
            return;
        };
        let gl = &self.gl;
        let opacity = piece.shape.opacity;
        self.placed(piece.world());
        self.painted(tinted(piece.color, selected), opacity);
        self.lit(true);
        // SAFETY: as above.
        unsafe {
            gl.depth_mask(opacity >= 1.0);
            // The lines along the edges go in front of the faces they are on.
            gl.enable(glow::POLYGON_OFFSET_FILL);
            gl.polygon_offset(1.0, 1.0);
        }
        self.draw_it(glow::TRIANGLES, &known.mesh);
        self.lit(false);
        // SAFETY: as above.
        unsafe { gl.disable(glow::POLYGON_OFFSET_FILL) };
        // Dark pieces have light lines, or none would show.
        let dark = piece.color.iter().sum::<f64>() < 0.75;
        let line = if dark { [0.6; 3] } else { [0.11, 0.11, 0.13] };
        self.painted(line, if opacity < 1.0 { 0.25 } else { 0.75 });
        self.draw_it(glow::LINES, &known.creases);
        // SAFETY: as above.
        unsafe { gl.depth_mask(true) };
    }

    /// Closes a piece where the section cuts it: wherever more of its backs
    /// than of its fronts are behind the cut, the cut is in the piece.
    fn fill(&self, piece: &Piece, selected: bool, plane: (DVec3, f64), viewer: &Viewer) {
        let Some(known) = self.known.get(&piece.id) else {
            return;
        };
        let Some(outline) = known.outline.as_ref().filter(|o| o.lines.count > 0) else {
            return;
        };
        let gl = &self.gl;
        self.placed(piece.world());
        self.cut_by(plane);
        // SAFETY: as above.
        unsafe {
            gl.enable(glow::STENCIL_TEST);
            gl.enable(glow::CULL_FACE);
            gl.color_mask(false, false, false, false);
            gl.depth_mask(false);
            gl.disable(glow::DEPTH_TEST);
            gl.stencil_func(glow::ALWAYS, 0, 0xff);
            for (culled, counts) in [
                (glow::FRONT, glow::INCR_WRAP),
                (glow::BACK, glow::DECR_WRAP),
            ] {
                gl.cull_face(culled);
                gl.stencil_op(counts, counts, counts);
                self.draw_it(glow::TRIANGLES, &known.mesh);
            }
            gl.disable(glow::CULL_FACE);
            gl.color_mask(true, true, true, true);
            gl.depth_mask(true);
            gl.enable(glow::DEPTH_TEST);
            gl.stencil_func(glow::NOTEQUAL, 0, 0xff);
            // This clears the count too, for the next piece.
            gl.stencil_op(glow::ZERO, glow::ZERO, glow::ZERO);
        }
        self.placed(DAffine3::IDENTITY);
        self.cut_by(EVERYTHING);
        self.painted([1.0; 3], 1.0);
        let (normal, by) = plane;
        let [low, high] = piece.seen();
        let middle = low.midpoint(high);
        let middle = middle - normal * (normal.dot(middle) + by);
        let reach = low.distance(high);
        let across = normal.any_orthonormal_vector();
        let (u, v) = (across * reach, normal.cross(across) * reach);
        // A cut face is darker than the piece, and a little red.
        let [r, g, b] = tinted(piece.color, selected);
        let color = [0.66 * r + 0.11, 0.66 * g + 0.03, 0.66 * b + 0.03];
        let square = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
            .map(|(s, t)| corner(middle + u * s + v * t, color, 1.0));
        self.draw_once(glow::TRIANGLE_STRIP, &square);
        // SAFETY: as above.
        unsafe { gl.disable(glow::STENCIL_TEST) };
        // A hair to the side that is seen, so that the cut doesn't hide it.
        let hair = viewer.camera.pixel(viewer.size).clamp(1e-4, 0.05);
        self.placed(DAffine3::from_translation(-normal * hair) * piece.world());
        self.painted([0.06, 0.06, 0.08], 1.0);
        self.draw_it(glow::LINES, &outline.lines);
    }

    /// Draws a pick over everything else.
    fn mark(&self, pick: &Pick, color: [f32; 3]) {
        let of = |points: &[DVec3], opacity| -> Vec<[f32; 7]> {
            points.iter().map(|&p| corner(p, color, opacity)).collect()
        };
        match &pick.kind {
            PickKind::Face { corners, .. } => {
                self.draw_once(glow::TRIANGLES, &of(corners, 0.4));
                return;
            }
            PickKind::Edge(edge) => self.draw_once(glow::LINE_STRIP, &of(&edge.points(), 1.0)),
            PickKind::Point => {}
        }
        self.draw_once(glow::POINTS, &of(&[pick.place()], 1.0));
    }

    fn draw_handles(&self, viewer: &Viewer) {
        let points: Vec<[f32; 7]> = viewer
            .handles()
            .into_iter()
            .map(|([x, y], [r, g, b, a])| {
                let at = DVec2::new(x.into(), y.into()) / viewer.size * 2.0;
                corner(DVec3::new(at.x - 1.0, 1.0 - at.y, 0.0), [r, g, b], a)
            })
            .collect();
        if !points.is_empty() {
            self.seen_by(DMat4::IDENTITY);
            self.draw_once(glow::TRIANGLES, &points);
        }
    }
}
