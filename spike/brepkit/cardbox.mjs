// The card box's panels (python/designs/card_box.py, less its art), drawn
// with brepkit's kernel alone. A spike: it follows the Python step for step,
// under the same names, so that what differs is the kernel.

import pkg from 'brepkit-wasm';

const { BrepKernel } = pkg;

export const FACES = ['left', 'right', 'front', 'back', 'floor', 'top'];
export const WALLS = ['front', 'back', 'left', 'right'];
const AXIS = { left: 0, right: 0, front: 1, back: 1, floor: 2, top: 2 };
const FAR = new Set(['right', 'back', 'top']);

const sign = (face) => (FAR.has(face) ? 1 : -1);
const outward = (face) => [0, 1, 2].map((k) => (k === AXIS[face] ? sign(face) : 0));
const cross = (a, b) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const neg = (a) => a.map((v) => -v);

const MAGNETS = {
  size: [19, 9, 2.5],
  clearance: 0.12,
  slack: 0.3,
  glue_gap: 0.4,
  crush: 0.1,
  rib_width: 1.2,
  rib_tip_width: 0.4,
  skin: 0.84,
  cover: 0.4,
};

const DEFAULTS = {
  sleeve: [66.5, 92.5],
  stack: 40,
  margin: [2.0, 0.0, 2.0],
  wall_thickness: 2.04,
  seam_drop: 25,
  lid_back_height: 14,
  outer_chamfer: 0.6,
  ease: 0.24,
  mitre: 1,
  glue_break: 0.32,
  relief: 0.24,
  key_width: 14,
  key_height: 2.5,
  key_lean: 1.25,
  key_clearance: 0.05,
};

/** A counter-clockwise polygon grown by d, its corners mitred. */
function offsetPolygon(points, d) {
  const moved = (a, b) => {
    const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
    const n = Math.hypot(dx, dy);
    return [[a[0] + (d * dy) / n, a[1] - (d * dx) / n], [dx, dy]];
  };
  return points.map((p, i) => {
    const a = points.at(i - 1);
    const b = points[(i + 1) % points.length];
    const [[ax, ay], [ux, uy]] = moved(a, p);
    const [[bx, by], [vx, vy]] = moved(p, b);
    const t = ((bx - ax) * vy - (by - ay) * vx) / (ux * vy - uy * vx);
    return [ax + t * ux, ay + t * uy];
  });
}

export class CardBox {
  /**
   * `options.fusePocket` draws a magnet's pocket as the Python does, as one
   * solid: its room fused with the notch through its cover. Without it, the
   * two are cut from the wall one after the other.
   */
  constructor(args = {}, options = {}) {
    Object.assign(this, DEFAULTS, args);
    this.magnets = { ...MAGNETS, ...args.magnets };
    this.options = { fusePocket: true, ...options };
    this.k = new BrepKernel();
    this.cache = {};

    const m = this.magnets;
    m.depth = m.size[2] + m.clearance / 2;
    m.reach = m.cover + m.size[1] + m.slack;
    this.thickness = [this.wall_thickness, m.depth + m.skin, this.wall_thickness];
    this.cavity = [
      this.sleeve[0] + this.margin[0],
      this.stack + this.margin[1],
      this.sleeve[1] + this.margin[2],
    ];
    this.size = this.cavity.map((c, i) => c + 2 * this.thickness[i]);
    const back = this.size[2] - this.lid_back_height;
    this.seam = [back - this.seam_drop, back];
    this.magnetSpan = [this.key_width / 2 + this.key_clearance, this.cavity[0] / 2];

    // What the Python asserts: the box these measures can't make.
    const [key, corner] = this.magnetSpan;
    const problems = [
      [
        this.size[2] - this.wall_thickness - this.seam[1] >= m.reach + m.glue_gap + 1,
        'lid too short at the back for its magnets',
      ],
      [
        corner - key >= m.size[0] + 2 * (m.glue_gap + 1),
        'no room for a magnet between the key and the corner',
      ],
      [this.ease <= 0.5, 'ease reaches under the keys'],
      [this.key()[0][0] < this.cavity[1] / 2, "the sides' keys run off their seam's slope"],
    ];
    for (const [ok, why] of problems) if (!ok) throw new RangeError(why);
  }

  lo(axis) {
    return axis === 0 ? -this.size[0] / 2 : 0;
  }
  hi(axis) {
    return axis === 0 ? this.size[0] / 2 : this.size[axis];
  }
  out(face) {
    return FAR.has(face) ? this.hi(AXIS[face]) : this.lo(AXIS[face]);
  }
  in(face) {
    return this.out(face) - sign(face) * this.thickness[AXIS[face]];
  }

  once(name, draw) {
    return (this.cache[name] ??= draw());
  }

  // Drawing

  /** Corner to corner. */
  box(lo, hi) {
    const solid = this.k.makeBox(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]);
    // Row-major; makeBox's corner is at the origin.
    this.k.transformSolid(solid, [1, 0, 0, lo[0], 0, 1, 0, lo[1], 0, 0, 1, lo[2], 0, 0, 0, 1]);
    return solid;
  }

  /** A polygon of 2D points, each put in space by `at`. */
  polygon(points, at) {
    return this.k.makePolygon(points.flatMap(([u, v]) => at(u, v)));
  }

  /** That polygon, extruded `depth` along `dir`. */
  prism(points, at, dir, depth) {
    return this.k.extrude(this.polygon(points, at), ...dir, depth);
  }

  cutAll(solid, tools) {
    return tools.reduce((a, b) => this.k.cut(a, b), solid);
  }

  // The panels, as regions of the box

  outer() {
    return this.once('outer', () => {
      const [bx, by, bz] = this.size;
      const solid = this.box([-bx / 2, 0, 0], [bx / 2, by, bz]);
      return this.k.chamfer(solid, this.k.getSolidEdges(solid), this.outer_chamfer);
    });
  }

  /** A cut along the edge panels a and b share: points in (depth below a's
   * outside face, depth below b's), extruded the edge's length. */
  edge(a, b, points) {
    const [ea, eb] = [neg(outward(a)), neg(outward(b))];
    const along = cross(ea, eb);
    const length = Math.max(...this.size);
    const origin = [0, this.size[1] / 2, this.size[2] / 2];
    origin[AXIS[a]] = this.out(a);
    origin[AXIS[b]] = this.out(b);
    const at = (p, q) => origin.map((o, k) => o + p * ea[k] + q * eb[k] - length * along[k]);
    return this.prism(points, at, along, 2 * length);
  }

  /** All of the box that's this panel's: its face's slab, less what each
   * joint gives its neighbor. */
  region(face) {
    const axis = AXIS[face];
    const thick = this.thickness[axis];
    const lo = [0, 1, 2].map((k) => this.lo(k));
    const hi = [0, 1, 2].map((k) => this.hi(k));
    if (FAR.has(face)) lo[axis] = hi[axis] - thick;
    else hi[axis] = lo[axis] + thick;
    const big = 2 * Math.max(...this.size);
    const { mitre, ease, relief } = this;
    const cuts = [];
    for (const other of FACES) {
      const otherAxis = AXIS[other];
      if (otherAxis === axis) continue;
      if (axis > otherAxis) {
        cuts.push(
          this.edge(face, other, [
            [-1, -1],
            [mitre, mitre],
            [thick - relief, mitre],
            [thick, mitre + relief],
            [big, mitre + relief],
            [big, -1],
          ]),
        );
      } else {
        const rabbet = this.thickness[otherAxis];
        const trough = mitre - this.glue_break;
        cuts.push(
          this.edge(other, face, [
            [-1, -1],
            [trough, trough],
            [mitre, trough],
            [mitre, mitre],
            [rabbet, mitre],
            [rabbet, thick - ease],
            [rabbet + ease, thick],
            [rabbet + ease, big],
            [-1, big],
          ]),
        );
      }
    }
    return this.cutAll(this.box(lo, hi), cuts);
  }

  /** A panel's region of the box, with its chamfers. */
  blank(face) {
    return this.once(`blank ${face}`, () => this.k.intersect(this.region(face), this.outer()));
  }

  // The seam

  key(clearance = 0) {
    const [half, height, lean] = [this.key_width / 2, this.key_height, this.key_lean];
    const flank = Math.hypot(lean, height);
    const foot = half + (clearance * flank) / height;
    const top = half - lean + (clearance * (flank - lean)) / height;
    const peak = height + clearance;
    return [
      [foot, 0],
      [top, peak],
      [-top, peak],
      [-foot, 0],
    ];
  }

  belowSeam(wall, clearance) {
    const big = 2 * Math.max(...this.size);
    const [front, back] = this.seam;
    const key = this.key(clearance);
    if (wall === 'front' || wall === 'back') {
      const z = wall === 'front' ? front : back;
      return [[-big, -big], [big, -big], [big, z], ...key.map(([a, up]) => [a, z + up]), [-big, z]];
    }
    const thick = this.thickness[1];
    const slope = this.seam_drop / this.cavity[1];
    const mid = this.size[1] / 2;
    return [
      [-big, -big],
      [big, -big],
      [big, back],
      [this.size[1] - thick, back],
      ...key.map(([a, up]) => [mid + a, front + slope * (mid + a - thick) + up]),
      [thick, front],
      [-big, front],
    ];
  }

  /** A ruled loft through outlines in a wall's coordinates, each where it is
   * along the wall's axis. */
  across(wall, sections) {
    const faces = sections.map(([points, n]) =>
      this.polygon(points, (u, z) => (AXIS[wall] === 1 ? [u, n, z] : [n, u, z])),
    );
    return this.k.loft(faces);
  }

  /** Below the seam, keys grown by `clearance`, through the wall, flaring
   * from `ease` short of the inside face. */
  split(wall, flare, clearance) {
    const inward = -sign(wall);
    const [out, inside, over] = [this.out(wall), this.in(wall), 0.5];
    const outline = this.belowSeam(wall, clearance);
    return this.across(wall, [
      [outline, out - inward],
      [outline, inside - inward * this.ease],
      [offsetPolygon(outline, flare * (this.ease + over)), inside + inward * over],
    ]);
  }

  // Magnets

  /** A wall's magnets' frames: each puts (x along the wall, y into it from
   * its inside face, z away from the seam) in space. */
  magnetFrames(wall, lid) {
    const into = outward(wall);
    const away = [0, 0, lid ? 1 : -1];
    const x = cross(into, away);
    const z = this.seam[wall === 'front' ? 0 : 1];
    return [-1, 1].map((sx) => {
      const origin = [(sx * (this.magnetSpan[0] + this.magnetSpan[1])) / 2, this.in(wall), z];
      return {
        into,
        at: (px, py, pz) => origin.map((o, k) => o + px * x[k] + py * into[k] + pz * away[k]),
      };
    });
  }

  /** A magnet's pocket in a frame, as the solids to cut from its wall. */
  pocket(frame) {
    const m = this.magnets;
    const half = m.size[0] / 2 + m.glue_gap;
    const far = m.reach + m.glue_gap;
    const over = 0.5;
    const rect = (cx, cz, w, h) => [
      [cx - w / 2, cz - h / 2],
      [cx + w / 2, cz - h / 2],
      [cx + w / 2, cz + h / 2],
      [cx - w / 2, cz + h / 2],
    ];
    // Drawn `from` in front of the inside face, to `depth` into the wall.
    const intoWall = (points, from, depth) =>
      this.prism(points, (x, z) => frame.at(x, -from, z), frame.into, depth + from);

    const ribs = [];
    for (const f of [0.25, 0.75]) {
      const zc = m.cover + f * m.size[1];
      for (const sx of [-1, 1]) {
        const tip = half - m.glue_gap - m.crush;
        ribs.push(
          [
            [half + 1, zc - m.rib_width / 2],
            [half + 1, zc + m.rib_width / 2],
            [half, zc + m.rib_width / 2],
            [tip, zc + m.rib_tip_width / 2],
            [tip, zc - m.rib_tip_width / 2],
            [half, zc - m.rib_width / 2],
          ].map(([x, z]) => [sx * x, z]),
        );
      }
    }
    const pads = [-1, 1].map((sx) => rect((sx * m.size[0]) / 4, far, 2, 2 * m.glue_gap));
    // The Python takes the ribs and pads from the room in 2D. The kernel has
    // no 2D booleans, so they're taken from it as solids, drawn past it.
    const room = this.cutAll(
      intoWall(rect(0, (m.cover + far) / 2, 2 * half, far - m.cover), over, m.depth),
      [...ribs, ...pads].map((points) => intoWall(points, over + 1, m.depth + 1)),
    );
    const notch = intoWall(rect(0, (m.cover - 1) / 2, 2 * half, m.cover + 1), over, this.ease);
    return this.options.fusePocket ? [this.k.fuse(room, notch)] : [room, notch];
  }

  // The panels

  /** A panel as it is in the box, but for its art: a wall's body piece by
   * its face, its lid piece as "lid front" and so on. */
  shell(panel) {
    return this.once(`shell ${panel}`, () => {
      if (panel === 'floor' || panel === 'top') return this.blank(panel);
      const lid = panel.startsWith('lid ');
      const wall = panel.replace('lid ', '');
      let piece = lid
        ? this.k.cut(this.blank(wall), this.split(wall, 1, this.key_clearance))
        : this.k.intersect(this.blank(wall), this.split(wall, -1, 0));
      if (wall === 'front' || wall === 'back') {
        const pockets = this.magnetFrames(wall, lid).flatMap((f) => this.pocket(f));
        piece = this.cutAll(piece, pockets);
      }
      return piece;
    });
  }

  static panels() {
    return [...WALLS, ...WALLS.map((w) => `lid ${w}`), 'floor', 'top'];
  }

  measure(solid) {
    const k = this.k;
    const [faces, edges] = k.getEntityCounts(solid);
    return {
      volume: k.volume(solid, 0.01),
      area: k.surfaceArea(solid, 0.01),
      bbox: [...k.boundingBox(solid)],
      faces,
      edges,
      solids: k.getSolidPieces(solid).length,
      valid: k.validateSolid(solid) === 0,
    };
  }
}
