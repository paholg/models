// What the card box's flat panels don't ask of the kernel, and its art and
// the trays do: curved inlays, layered art, glyph outlines, offsets, fillets.
// Each test checks a volume against one worked out by hand, or (the fillets)
// against build123d's, from fillets.py.
//
//     node features.mjs [FONT.ttf]

import fs from 'node:fs';
import opentype from 'opentype.js';
import pkg from 'brepkit-wasm';

const k = new pkg.BrepKernel();
const rows = [];
const steps = {};

function test(name, draw) {
  const before = k.meshFallbackCount();
  const start = performance.now();
  let row;
  try {
    const { solid, expect, note = '' } = draw();
    const volume = k.volume(solid, 0.001);
    const valid = k.validateSolid(solid) === 0;
    const fallbacks = k.meshFallbackCount() - before;
    const rel = expect === undefined ? NaN : (volume - expect) / expect;
    // 1e-4: the curved ones are measured from a mesh.
    const ok = valid && !fallbacks && (Number.isNaN(rel) || Math.abs(rel) < 1e-4);
    row = { name, ok, volume, expect, rel, valid, fallbacks, note };
    steps[name] = solid;
  } catch (e) {
    row = { name, ok: false, error: String(e).split('\n')[0].slice(0, 110) };
  }
  row.ms = performance.now() - start;
  rows.push(row);
}

// A panel like the box's front, its outside face at y = 0; art is drawn in
// (x across, z up), from 0.5 outside the face to 0.6 into it.
const DEPTH = 0.6;
const OVER = 0.5;
const PANEL = [80, 3, 90];
const panel = () => {
  const s = k.makeBox(...PANEL);
  k.transformSolid(s, [1, 0, 0, -PANEL[0] / 2, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
  return s;
};
const panelVolume = PANEL[0] * PANEL[1] * PANEL[2];
const onFace = (x, z) => [x, -OVER, z];
const sink = (face) => k.extrude(face, 0, 1, 0, DEPTH + OVER);

/** A circle's face on the art's plane: makeCircleFace's is a polygon. */
function circle(cx, cz, r) {
  return k.makeFaceFromWire(k.makeWire([k.makeCircleEdge(...onFace(cx, cz), 0, -1, 0, r)], true));
}

/** A rounded rectangle's wire, of lines and arcs. */
function roundedRect(cx, cz, w, h, r) {
  const [x0, x1, z0, z1] = [cx - w / 2, cx + w / 2, cz - h / 2, cz + h / 2];
  const line = (a, b) => k.makeLineEdge(...onFace(...a), ...onFace(...b));
  // Counter-clockwise as drawn in (x, z), which is about -y.
  const arc = (a, b, c) => k.makeCircleArc3d(...onFace(...a), ...onFace(...b), ...onFace(...c), 0, -1, 0);
  return k.makeWire(
    [
      line([x0 + r, z0], [x1 - r, z0]),
      arc([x1 - r, z0], [x1, z0 + r], [x1 - r, z0 + r]),
      line([x1, z0 + r], [x1, z1 - r]),
      arc([x1, z1 - r], [x1 - r, z1], [x1 - r, z1 - r]),
      line([x1 - r, z1], [x0 + r, z1]),
      arc([x0 + r, z1], [x0, z1 - r], [x0 + r, z1 - r]),
      line([x0, z1 - r], [x0, z0 + r]),
      arc([x0, z0 + r], [x0 + r, z0], [x0 + r, z0 + r]),
    ],
    true,
  );
}
const roundedArea = (w, h, r) => w * h - (4 - Math.PI) * r * r;

// Inlays

test('circle: inlay (art & panel)', () => ({
  solid: k.intersect(sink(circle(0, 45, 15)), panel()),
  expect: Math.PI * 15 ** 2 * DEPTH,
}));
test('circle: panel less art', () => ({
  solid: k.cut(panel(), sink(circle(0, 45, 15))),
  expect: panelVolume - Math.PI * 15 ** 2 * DEPTH,
}));
test('rounded rect: inlay', () => ({
  solid: k.intersect(sink(k.makeFaceFromWire(roundedRect(0, 45, 50, 70, 6))), panel()),
  expect: roundedArea(50, 70, 6) * DEPTH,
}));
test('rounded rect: panel less art', () => ({
  solid: k.cut(panel(), sink(k.makeFaceFromWire(roundedRect(0, 45, 50, 70, 6)))),
  expect: panelVolume - roundedArea(50, 70, 6) * DEPTH,
}));
test('art at the panel edge, trimmed to it', () => ({
  // Half the circle hangs off the side.
  solid: k.intersect(sink(circle(40, 45, 15)), panel()),
  expect: (Math.PI * 15 ** 2 * DEPTH) / 2,
}));

// Layers: the Python takes the layers over one from it in 2D. Here that's
// two prisms between the same two planes, caps on caps.
const lens = (r1, r2, d) => {
  const a = r1 ** 2 * Math.acos((d * d + r1 * r1 - r2 * r2) / (2 * d * r1));
  const b = r2 ** 2 * Math.acos((d * d + r2 * r2 - r1 * r1) / (2 * d * r2));
  const c = Math.sqrt((-d + r1 + r2) * (d + r1 - r2) * (d - r1 + r2) * (d + r1 + r2)) / 2;
  return a + b - c;
};
test('layers: a circle less one inside it', () => ({
  solid: k.cut(sink(circle(0, 45, 15)), sink(circle(2, 47, 8))),
  expect: Math.PI * (15 ** 2 - 8 ** 2) * (DEPTH + OVER),
}));
test('layers: a circle less one across its edge', () => ({
  solid: k.cut(sink(circle(0, 45, 15)), sink(circle(14, 45, 8))),
  expect: (Math.PI * 15 ** 2 - lens(15, 8, 14)) * (DEPTH + OVER),
}));
test('layers: a rounded rect less a circle, as a face with a hole', () => ({
  solid: sink(
    k.addHolesToFace(k.makeFaceFromWire(roundedRect(0, 45, 50, 70, 6)), [
      k.getFaceOuterWire(circle(0, 45, 15)),
    ]),
  ),
  expect: (roundedArea(50, 70, 6) - Math.PI * 15 ** 2) * (DEPTH + OVER),
}));

// Offsets: the Set box's shapes are outlines, shape - offset(shape, -line).
for (const join of ['arc', 'intersection']) {
  test(`offset: a rounded rect's outline, 1.5 in (${join})`, () => {
    const outer = k.makeFaceFromWire(roundedRect(0, 45, 50, 70, 6));
    const inner = k.offsetWireWithJoinType(outer, -1.5, join);
    return {
      solid: sink(k.addHolesToFace(outer, [inner])),
      expect: (roundedArea(50, 70, 6) - roundedArea(47, 67, 4.5)) * (DEPTH + OVER),
    };
  });
}
test('offset: a polygon, 2 out, round corners', () => {
  const face = k.makePolygon([[-10, 30], [10, 30], [10, 60], [-10, 60]].flatMap((p) => onFace(...p)));
  return {
    solid: sink(k.makeFaceFromWire(k.offsetWireWithJoinType(face, 2, 'arc'))),
    expect: (20 * 30 + 2 * 2 * (20 + 30) + Math.PI * 4) * (DEPTH + OVER),
  };
});

// Text: a font's outlines, as lines and Bézier curves, the counters as holes.
// SVG paths are made of the same, and arcs.
const fontPath =
  process.argv[2] ??
  fs
    .readdirSync('/run/current-system/sw/share/X11/fonts', { recursive: true })
    .map((f) => `/run/current-system/sw/share/X11/fonts/${f}`)
    .find((f) => /DejaVuSerif-Bold\.ttf$/.test(f));

function glyphContours(text, size, x, z) {
  const font = opentype.parse(fs.readFileSync(fontPath).buffer);
  const contours = [];
  let current;
  let at;
  for (const c of font.getPath(text, x, 0, size).commands) {
    // The font's y runs down the page.
    const p = (px, py) => [px, z - py];
    if (c.type === 'M') {
      current = [];
      contours.push(current);
      at = p(c.x, c.y);
    } else if (c.type === 'L') {
      const to = p(c.x, c.y);
      if (Math.hypot(to[0] - at[0], to[1] - at[1]) > 1e-9) current.push([at, to]);
      at = to;
    } else if (c.type === 'Q') {
      const to = p(c.x, c.y);
      current.push([at, p(c.x1, c.y1), to]);
      at = to;
    } else if (c.type === 'C') {
      const to = p(c.x, c.y);
      current.push([at, p(c.x1, c.y1), p(c.x2, c.y2), to]);
      at = to;
    } else if (c.type === 'Z') {
      const first = current[0][0];
      if (Math.hypot(first[0] - at[0], first[1] - at[1]) > 1e-9) current.push([at, first]);
    }
  }
  return contours.filter((c) => c.length);
}

/** A Bézier segment's points, for its area and for what's inside what. */
function flatten(segment, n = 64) {
  const out = [];
  for (let i = 0; i < n; i++) {
    const t = i / n;
    let pts = segment;
    while (pts.length > 1) {
      pts = pts.slice(1).map((q, j) => [pts[j][0] + t * (q[0] - pts[j][0]), pts[j][1] + t * (q[1] - pts[j][1])]);
    }
    out.push(pts[0]);
  }
  return out;
}
const shoelace = (pts) => pts.reduce((s, p, i) => s + p[0] * pts[(i + 1) % pts.length][1] - pts[(i + 1) % pts.length][0] * p[1], 0) / 2;
const inside = ([x, y], pts) =>
  pts.reduce((odd, a, i) => {
    const b = pts[(i + 1) % pts.length];
    return a[1] > y !== b[1] > y && x < a[0] + ((y - a[1]) * (b[0] - a[0])) / (b[1] - a[1]) ? !odd : odd;
  }, false);

function contourWire(contour) {
  const edges = contour.map((seg) => {
    const [a, b] = [onFace(...seg[0]), onFace(...seg.at(-1))];
    if (seg.length === 2) return k.makeLineEdge(...a, ...b);
    const degree = seg.length - 1;
    const knots = [...Array(degree + 1).fill(0), ...Array(degree + 1).fill(1)];
    return k.makeNurbsEdge(...a, ...b, degree, knots, seg.flatMap((p) => onFace(...p)), seg.map(() => 1));
  });
  return k.makeWire(edges, true);
}

/** Text's faces, and their area. */
function textFaces(text, size, x, z) {
  const contours = glyphContours(text, size, x, z).map((c) => {
    const pts = c.flatMap((seg) => flatten(seg));
    return { contour: c, pts, area: shoelace(pts) };
  });
  // A glyph's outline runs one way and its counters the other: the outlines
  // are those inside no other contour.
  const outers = contours.filter((c) => !contours.some((o) => o !== c && inside(c.pts[0], o.pts)));
  let area = 0;
  const faces = outers.map((outer) => {
    const holes = contours.filter((c) => c !== outer && inside(c.pts[0], outer.pts));
    area += Math.abs(outer.area) - holes.reduce((s, h) => s + Math.abs(h.area), 0);
    const face = k.makeFaceFromWire(contourWire(outer.contour));
    return holes.length ? k.addHolesToFace(face, holes.map((h) => contourWire(h.contour))) : face;
  });
  return { faces, area, contours: contours.length };
}

if (fontPath) {
  const word = 'SET & 8';
  test(`text: "${word}" as solids, fused`, () => {
    const { faces, area, contours } = textFaces(word, 16, -32, 40);
    return {
      solid: k.fuseAll(faces.map(sink)),
      expect: area * (DEPTH + OVER),
      note: `${faces.length} faces of ${contours} contours`,
    };
  });
  test(`text: "${word}" inlay`, () => {
    const { faces, area } = textFaces(word, 16, -32, 40);
    return { solid: k.intersect(k.fuseAll(faces.map(sink)), panel()), expect: area * DEPTH };
  });
  test(`text: panel less "${word}"`, () => {
    const { faces, area } = textFaces(word, 16, -32, 40);
    return {
      solid: faces.map(sink).reduce((a, b) => k.cut(a, b), panel()),
      expect: panelVolume - area * DEPTH,
    };
  });
  test('text: small, 4 mm, panel less it', () => {
    const { faces, area } = textFaces('Fox in the Forest', 4, -30, 20);
    return {
      solid: faces.map(sink).reduce((a, b) => k.cut(a, b), panel()),
      expect: panelVolume - area * DEPTH,
      note: `${faces.length} faces`,
    };
  });
} else {
  rows.push({ name: 'text', ok: false, error: 'no font found: pass one' });
}

// Fillets, as the trays have them: a block with a pocket.
const reference = fs.existsSync('out/fillets.json')
  ? JSON.parse(fs.readFileSync('out/fillets.json', 'utf8'))
  : {};
const BLOCK = [60, 40, 20];
const FLOOR = 2;
const WALL = 5;
function tray() {
  const block = k.makeBox(...BLOCK);
  const pocket = k.makeBox(BLOCK[0] - 2 * WALL, BLOCK[1] - 2 * WALL, BLOCK[2]);
  k.transformSolid(pocket, [1, 0, 0, WALL, 0, 1, 0, WALL, 0, 0, 1, FLOOR, 0, 0, 0, 1]);
  return k.cut(block, pocket);
}
/** A solid's edges whose ends both pass `where`. */
function edges(solid, where) {
  return [...k.getSolidEdges(solid)].filter((e) => {
    const v = k.getEdgeVertices(e);
    return where([v[0], v[1], v[2]], [v[3], v[4], v[5]]);
  });
}
const near = (a, b) => Math.abs(a - b) < 1e-6;
const inPocket = (p) => p[0] > 1 && p[0] < BLOCK[0] - 1 && p[1] > 1 && p[1] < BLOCK[1] - 1;
const vertical = (a, b) => near(a[0], b[0]) && near(a[1], b[1]) && !near(a[2], b[2]);
const picks = {
  'pocket corners': (s) => edges(s, (a, b) => vertical(a, b) && inPocket(a)),
  'outside corners': (s) => edges(s, (a, b) => vertical(a, b) && !inPocket(a)),
  'top rim': (s) => edges(s, (a, b) => near(a[2], BLOCK[2]) && near(b[2], BLOCK[2])),
  'pocket floor': (s) => edges(s, (a, b) => near(a[2], FLOOR) && near(b[2], FLOOR) && inPocket(a) && inPocket(b)),
  foot: (s) => edges(s, (a, b) => near(a[2], 0) && near(b[2], 0)),
};
// Each a chain of [what, which edges, by how much], as fillets.py has them.
const chains = {
  'fillet: pocket corners 3': [['fillet', 'pocket corners', 3]],
  'fillet: outside corners 3': [['fillet', 'outside corners', 3]],
  'fillet: top rim 1, corners sharp': [['fillet', 'top rim', 1]],
  'fillet: pocket floor 2, corners sharp': [['fillet', 'pocket floor', 2]],
  'fillet: all corners 3, then top rim 1': [
    ['fillet', 'pocket corners', 3],
    ['fillet', 'outside corners', 3],
    ['fillet', 'top rim', 1],
  ],
  'fillet: pocket corners 3, then floor 2': [
    ['fillet', 'pocket corners', 3],
    ['fillet', 'pocket floor', 2],
  ],
  'tray: corners 3, foot chamfer 0.6, rim 1, floor 2': [
    ['fillet', 'pocket corners', 3],
    ['fillet', 'outside corners', 3],
    ['chamfer', 'foot', 0.6],
    ['fillet', 'top rim', 1],
    ['fillet', 'pocket floor', 2],
  ],
};
for (const engine of ['fillet', 'filletV2']) {
  for (const [name, chain] of Object.entries(chains)) {
    test(`${name}${engine === 'fillet' ? '' : ' (v2 engine)'}`, () => {
      let solid = tray();
      const counts = [];
      for (const [what, which, by] of chain) {
        const picked = picks[which](solid);
        counts.push(picked.length);
        solid = k[what === 'chamfer' ? 'chamfer' : engine](solid, picked, by);
      }
      return { solid, expect: reference[name]?.volume, note: `edges ${counts.join(', ')}` };
    });
  }
}
test('fillet: every edge of a box, 2', () => {
  const [a, b, c, r] = [30, 20, 10, 2];
  const box = k.makeBox(a, b, c);
  const [x, y, z] = [a - 2 * r, b - 2 * r, c - 2 * r];
  return {
    solid: k.fillet(box, k.getSolidEdges(box), r),
    expect: x * y * z + 2 * r * (x * y + y * z + z * x) + Math.PI * r * r * (x + y + z) + (4 / 3) * Math.PI * r ** 3,
  };
});

// Report

fs.mkdirSync('out/features', { recursive: true });
for (const r of rows) {
  if (r.error) {
    console.log(`FAIL  ${r.name}\n        ${r.error}`);
    continue;
  }
  const rel = Number.isNaN(r.rel) ? 'no reference' : `${r.rel >= 0 ? '+' : ''}${r.rel.toExponential(1)}`;
  const flags = [!r.valid && 'INVALID', r.fallbacks && `${r.fallbacks} mesh fallbacks`, r.note].filter(Boolean);
  console.log(
    `${r.ok ? 'ok  ' : 'FAIL'}  ${r.name.padEnd(52)} ${r.volume.toFixed(3).padStart(10)} ${rel.padStart(13)} ${r.ms.toFixed(0).padStart(5)} ms  ${flags.join('; ')}`,
  );
  const slug = r.name.replace(/[^a-z0-9]+/gi, '_').toLowerCase();
  try {
    fs.writeFileSync(`out/features/${slug}.step`, k.exportStep(steps[r.name]));
  } catch (e) {
    console.log(`        STEP export failed: ${String(e).split('\n')[0]}`);
  }
}
console.log(`\n${rows.filter((r) => r.ok).length} of ${rows.length} ok`);
