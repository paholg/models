// The exact edges of a piece, and what two picks of a piece measure.

import * as THREE from 'three';

const NUMBERS = 14;
const LINE = 0;
const ARC = 1;

// The edges as crates/web packs them, each with an arc's center and radius.
export function edges(packed) {
  const all = [];
  for (let i = 0; i < packed.length; i += NUMBERS) {
    const at = (j) => new THREE.Vector3(packed[i + j], packed[i + j + 1], packed[i + j + 2]);
    const edge = {
      kind: ['line', 'arc', 'curve'][packed[i]],
      from: at(1),
      to: at(4),
      middle: at(7),
      along: at(10),
      length: packed[i + 13],
    };
    if (packed[i] === ARC) round(edge);
    if (packed[i] === LINE && edge.length < 1e-6) continue;
    all.push(edge);
  }
  return all;
}

// An arc's center is square to its middle's direction, and as far from its
// middle as from its ends.
function round(edge) {
  const chord = edge.from.clone().sub(edge.middle);
  const out = chord.clone().addScaledVector(edge.along, -chord.dot(edge.along));
  const height = out.length();
  if (height < 1e-9) {
    edge.kind = 'curve';
    return;
  }
  edge.radius = chord.lengthSq() / (2 * height);
  edge.center = edge.middle.clone().addScaledVector(out, edge.radius / height);
  edge.axis = out.normalize().cross(edge.along).normalize();
}

// The point of an edge nearest to `p`.
export function nearest(edge, p) {
  if (edge.kind === 'line') {
    return new THREE.Line3(edge.from, edge.to).closestPointToPoint(p, true, new THREE.Vector3());
  }
  const ends = [edge.from, edge.to, edge.middle];
  if (edge.kind === 'arc') {
    const flat = p.clone().sub(edge.center);
    flat.addScaledVector(edge.axis, -flat.dot(edge.axis));
    if (flat.length() > 1e-9) {
      const on = flat.setLength(edge.radius);
      const half = edge.length / edge.radius / 2;
      const middle = edge.middle.clone().sub(edge.center);
      if (on.angleTo(middle) <= half + 1e-6) return on.add(edge.center);
    }
  }
  return ends.reduce((a, b) => (a.distanceTo(p) < b.distanceTo(p) ? a : b)).clone();
}

// Points along an edge, to draw it by.
export function along(edge) {
  if (edge.kind !== 'arc') return [edge.from, edge.middle, edge.to];
  const angle = edge.length / edge.radius;
  const steps = Math.max(8, Math.ceil(angle / 0.1));
  const middle = edge.middle.clone().sub(edge.center);
  return Array.from({ length: steps + 1 }, (_, i) =>
    middle
      .clone()
      .applyAxisAngle(edge.axis, angle * (i / steps - 0.5))
      .add(edge.center),
  );
}

// An edge, moved by a matrix that keeps lengths.
export function moved(edge, matrix) {
  const out = { ...edge };
  for (const key of ['from', 'to', 'middle', 'center']) {
    if (edge[key]) out[key] = edge[key].clone().applyMatrix4(matrix);
  }
  for (const key of ['along', 'axis']) {
    if (edge[key]) out[key] = edge[key].clone().transformDirection(matrix);
  }
  return out;
}

export const mm = (value) => `${+value.toFixed(3)} mm`;
const point = (p) => p.toArray().map((v) => +v.toFixed(3)).join(', ');

// What one pick is, in rows of a name and a value.
export function describe(pick) {
  if (pick.kind === 'point') return [['Point', point(pick.at)]];
  if (pick.kind === 'face') {
    const rows = [['Face', pick.flat ? 'flat' : 'curved'], ['Area', `${+pick.area.toFixed(2)} mm²`]];
    if (pick.flat) rows.push(['Normal', point(pick.normal)]);
    return rows;
  }
  const { edge } = pick;
  const rows = [[{ line: 'Line', arc: 'Arc', curve: 'Curve' }[edge.kind], mm(edge.length)]];
  if (edge.kind === 'arc') {
    rows.push(['Radius', mm(edge.radius)], ['Diameter', mm(2 * edge.radius)]);
    rows.push(['Center', point(edge.center)]);
  }
  return rows;
}

// The direction a pick has, if it has one: a flat face's normal, or a line's.
function direction(pick) {
  if (pick.kind === 'face') return pick.flat ? pick.normal : null;
  return pick.edge?.kind === 'line' ? pick.edge.along : null;
}

const place = (pick) => (pick.edge?.kind === 'arc' ? pick.edge.center : pick.at);

// What lies between two picks: rows as above, and the ends of the line that
// was measured.
export function between(a, b) {
  const [u, v] = [direction(a), direction(b)];
  let [from, to] = [place(a), place(b)];
  const rows = [];
  if (u && v) {
    // A face's normal is square to it and a line is along itself, so a line
    // in a plane is at a right angle to the plane's normal.
    const mixed = a.kind !== b.kind;
    let angle = THREE.MathUtils.radToDeg(Math.acos(Math.min(1, Math.abs(u.dot(v)))));
    if (mixed) angle = 90 - angle;
    rows.push(['Angle', `${+angle.toFixed(3)}°`]);
    if (angle < 1e-3 && a.kind === 'edge' && b.kind === 'edge') {
      const across = to.clone().sub(from);
      to = from.clone().add(across.addScaledVector(u, -across.dot(u)));
    }
  }
  const face = [a, b].find((pick) => pick.kind === 'face' && pick.flat);
  const parallel = !rows.length || parseFloat(rows[0][1]) < 1e-3;
  if (face && parallel) {
    const other = face === a ? to : from;
    const gap = other.clone().sub(face.at).dot(face.normal);
    [from, to] = [other, other.clone().addScaledVector(face.normal, -gap)];
  }
  const across = to.clone().sub(from);
  rows.unshift(['Distance', mm(across.length())]);
  rows.push(['Δ x, y, z', point(across.set(...across.toArray().map(Math.abs)))]);
  return { rows, from, to };
}
