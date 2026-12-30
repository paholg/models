// The 3D view: pieces to look at, take apart, cut through and measure.

import * as THREE from 'three';
import { OrbitControls } from 'three/OrbitControls.js';
import { TransformControls } from 'three/TransformControls.js';
import { along, between, describe, edges, moved, nearest } from './geometry.js';

const PLAIN = [0.8, 0.8, 0.78];
const PICKED = 0x2f7bff;
// How near the pointer a corner or an edge has to be to be picked, in pixels.
const NEAR = 9;

const Z = new THREE.Vector3(0, 0, 1);

// One piece. Three groups are in each other: the outermost moves it when the
// view is exploded, the next is what a person moves, about the piece's
// middle, and the innermost puts the drawn shape where it belongs.
class Piece {
  constructor(shape, matrix, index) {
    this.shape = shape;
    this.index = index;
    this.name = shape.name;
    this.edges = edges(shape.edges);
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.BufferAttribute(shape.positions, 3));
    geometry.setAttribute('normal', new THREE.BufferAttribute(shape.normals, 3));
    geometry.computeBoundingSphere();
    this.geometry = geometry;
    const [r, g, b] = shape.color ?? PLAIN;
    this.color = new THREE.Color().setRGB(r, g, b, THREE.SRGBColorSpace);
    const opacity = shape.opacity ?? 1;
    this.material = new THREE.MeshStandardMaterial({
      color: this.color,
      roughness: 0.75,
      metalness: 0,
      side: THREE.DoubleSide,
      transparent: opacity < 1,
      opacity,
      depthWrite: opacity === 1,
      // Lines along the edges are drawn in front of the faces they are on.
      polygonOffset: true,
      polygonOffsetFactor: 1,
      polygonOffsetUnits: 1,
    });
    this.mesh = new THREE.Mesh(geometry, this.material);
    this.mesh.piece = this;
    const lines = new THREE.BufferGeometry();
    lines.setAttribute('position', new THREE.BufferAttribute(shape.creases, 3));
    // Dark pieces have light lines, or none would show.
    const dark = this.color.getHSL({}, THREE.SRGBColorSpace).l < 0.25;
    this.lineMaterial = new THREE.LineBasicMaterial({
      color: dark ? 0x9a9a9a : 0x1c1c22,
      transparent: true,
      opacity: opacity < 1 ? 0.25 : 0.75,
    });
    this.lines = new THREE.LineSegments(lines, this.lineMaterial);
    this.inner = new THREE.Group();
    this.inner.matrixAutoUpdate = false;
    this.inner.add(this.mesh, this.lines);
    this.mover = new THREE.Group();
    this.mover.add(this.inner);
    this.outer = new THREE.Group();
    this.outer.add(this.mover);
    this.box = new THREE.Box3().setFromBufferAttribute(geometry.attributes.position).applyMatrix4(matrix);
    this.home = this.box.getCenter(new THREE.Vector3());
    this.inner.matrix.makeTranslation(this.home.clone().negate()).multiply(matrix);
    this.goHome();
  }

  goHome() {
    this.mover.position.copy(this.home);
    this.mover.quaternion.identity();
  }

  get isHome() {
    return this.mover.position.distanceTo(this.home) < 1e-9 && Math.abs(this.mover.quaternion.w) > 1 - 1e-12;
  }

  bounds() {
    this.mesh.updateWorldMatrix(true, false);
    return this.geometry.boundingBox
      ? this.geometry.boundingBox.clone().applyMatrix4(this.mesh.matrixWorld)
      : (this.geometry.computeBoundingBox(), this.bounds());
  }

  dispose() {
    this.geometry.dispose();
    this.lines.geometry.dispose();
    this.material.dispose();
    this.lineMaterial.dispose();
  }
}

export class Viewer extends EventTarget {
  constructor(home) {
    super();
    this.home = home;
    this.renderer = new THREE.WebGLRenderer({ antialias: true, stencil: true });
    this.renderer.localClippingEnabled = true;
    this.renderer.setPixelRatio(window.devicePixelRatio);
    home.append(this.renderer.domElement);
    this.canvas = this.renderer.domElement;
    this.scene = new THREE.Scene();
    this.camera = new THREE.OrthographicCamera(-1, 1, 1, -1, -1e4, 1e4);
    this.camera.up.copy(Z);
    this.camera.position.set(-1, -1.4, 1.1).multiplyScalar(500);
    this.controls = new OrbitControls(this.camera, this.canvas);
    this.controls.zoomToCursor = true;
    this.controls.addEventListener('change', () => this.redraw());
    this.scene.add(new THREE.HemisphereLight(0xffffff, 0x8d8d99, 2.1));
    const light = new THREE.DirectionalLight(0xffffff, 1.7);
    light.position.set(-0.6, 0.9, 1);
    this.camera.add(light);
    this.scene.add(this.camera);
    this.root = new THREE.Group();
    this.overlay = new THREE.Group();
    this.caps = new THREE.Group();
    this.scene.add(this.root, this.caps, this.overlay);
    this.pieces = [];
    this.selected = new Set();
    this.picks = [];
    this.tool = 'select';
    this.exploded = 0;
    this.section = { on: false, axis: 'x', at: 0.5, flip: false };
    this.plane = new THREE.Plane();
    this.label = Object.assign(document.createElement('div'), { className: 'measured', hidden: true });
    home.append(this.label);
    this.gizmoAt = new THREE.Object3D();
    this.scene.add(this.gizmoAt);
    this.gizmo = new TransformControls(this.camera, this.canvas);
    this.gizmo.setSize(0.8);
    this.gizmo.addEventListener('dragging-changed', ({ value }) => {
      this.controls.enabled = !value;
      if (value) this.grab();
      else this.tell('moved');
    });
    this.gizmo.addEventListener('objectChange', () => this.drag());
    this.gizmo.addEventListener('change', () => this.redraw());
    this.scene.add(this.gizmo.getHelper());
    this.pointer();
    new ResizeObserver(() => this.resize()).observe(home);
    this.resize();
  }

  tell(type) {
    this.dispatchEvent(new Event(type));
  }

  // Draws a frame soon: only when something changed.
  redraw() {
    this.pending ??= requestAnimationFrame(() => {
      this.pending = null;
      this.scene.background = new THREE.Color(getComputedStyle(this.home).backgroundColor);
      this.renderer.render(this.scene, this.camera);
      this.placeLabel();
    });
  }

  resize() {
    const { clientWidth: width, clientHeight: height } = this.home;
    if (!width || !height) return;
    this.renderer.setSize(width, height);
    const half = (this.camera.top - this.camera.bottom) / 2;
    this.camera.left = (-half * width) / height;
    this.camera.right = (half * width) / height;
    this.camera.updateProjectionMatrix();
    this.redraw();
  }

  // Shows other shapes, each with the matrix to place it by. What a person
  // had moved, hidden or picked stays so, for pieces of the same name, when
  // `keep` is set: the same thing was drawn again.
  show(shapes, keep) {
    const before = new Map();
    const key = (piece, seen) => {
      const name = `${piece.shape.parent}/${piece.name}`;
      seen.set(name, (seen.get(name) ?? 0) + 1);
      return `${name}#${seen.get(name)}`;
    };
    const old = new Map();
    this.pieces.forEach((piece) => before.set(key(piece, old), piece));
    const picked = new Set(this.selected);
    this.select([]);
    this.measure([]);
    this.root.clear();
    const seen = new Map();
    this.pieces = shapes.map((shape, i) => new Piece(shape, shape.matrix, i));
    for (const piece of this.pieces) {
      this.root.add(piece.outer);
      const was = keep && before.get(key(piece, seen));
      if (!was) continue;
      piece.outer.visible = was.outer.visible;
      if (!was.isHome) {
        piece.mover.position.copy(was.mover.position).sub(was.home).add(piece.home);
        piece.mover.quaternion.copy(was.mover.quaternion);
      }
      if (picked.has(was)) this.selected.add(piece);
    }
    before.forEach((piece) => piece.dispose());
    this.explode(this.exploded);
    this.select([...this.selected]);
    if (!keep) this.fit();
    this.tell('pieces');
  }

  shown() {
    return this.pieces.filter((piece) => piece.outer.visible);
  }

  bounds(pieces = this.shown()) {
    return pieces.reduce((box, piece) => box.union(piece.bounds()), new THREE.Box3());
  }

  // Fits pieces in the view: as seen from `from`, if it's given.
  fit(from, pieces) {
    const box = this.bounds(pieces?.length ? pieces : undefined);
    if (box.isEmpty()) return;
    const middle = box.getCenter(new THREE.Vector3());
    const way = from ? new THREE.Vector3(...from) : this.camera.position.clone().sub(this.controls.target);
    this.look(middle, way, box.getSize(new THREE.Vector3()).length() / 2);
  }

  // Looks at a point from a direction, with this much around it in view.
  look(at, way, reach) {
    const far = Math.max(1000, 20 * reach);
    this.camera.position.copy(at).add(way.clone().setLength(far));
    [this.camera.near, this.camera.far] = [0, 2 * far];
    this.controls.target.copy(at);
    const { clientWidth: width, clientHeight: height } = this.home;
    const half = 1.05 * reach * Math.max(1, height / width);
    [this.camera.top, this.camera.bottom] = [half, -half];
    this.camera.zoom = 1;
    this.controls.update();
    this.resize();
  }

  view() {
    const { camera, controls } = this;
    return {
      position: camera.position.toArray(),
      target: controls.target.toArray(),
      size: [camera.top, camera.zoom, camera.far],
    };
  }

  restore({ position, target, size }) {
    this.camera.position.fromArray(position);
    this.controls.target.fromArray(target);
    [this.camera.top, this.camera.zoom, this.camera.far] = size;
    [this.camera.bottom, this.camera.near] = [-size[0], 0];
    this.controls.update();
    this.resize();
  }

  // Taking it apart.

  explode(by) {
    this.exploded = by;
    const middle = this.pieces
      .reduce((box, piece) => box.union(piece.box), new THREE.Box3())
      .getCenter(new THREE.Vector3());
    for (const piece of this.pieces) {
      piece.outer.position.copy(piece.home).sub(middle).multiplyScalar(by);
    }
    this.placeGizmo();
    this.cut();
  }

  hide(pieces, hidden) {
    pieces.forEach((piece) => (piece.outer.visible = !hidden));
    if (hidden) this.select([...this.selected].filter((piece) => !pieces.includes(piece)));
    this.cut();
    this.tell('pieces');
  }

  select(pieces) {
    this.selected.forEach((piece) => piece.material.emissive.set(0));
    this.selected = new Set(pieces);
    this.selected.forEach((piece) => piece.material.emissive.set(PICKED).multiplyScalar(0.35));
    this.placeGizmo();
    this.tell('selected');
    this.redraw();
  }

  use(tool) {
    this.tool = tool;
    if (tool !== 'measure') this.measure([]);
    this.hover(null);
    this.placeGizmo();
    this.tell('tool');
  }

  placeGizmo() {
    const moving = (this.tool === 'move' || this.tool === 'turn') && this.selected.size;
    if (!moving) {
      this.gizmo.detach();
      this.redraw();
      return;
    }
    this.gizmo.setMode(this.tool === 'move' ? 'translate' : 'rotate');
    this.gizmoAt.quaternion.identity();
    this.bounds([...this.selected]).getCenter(this.gizmoAt.position);
    this.gizmo.attach(this.gizmoAt);
    this.redraw();
  }

  grab() {
    this.gizmoAt.updateMatrix();
    this.from = this.gizmoAt.matrix.clone().invert();
    this.held = [...this.selected].map((piece) => {
      piece.mover.updateMatrix();
      return [piece, new THREE.Matrix4().makeTranslation(piece.outer.position).multiply(piece.mover.matrix)];
    });
  }

  drag() {
    this.gizmoAt.updateMatrix();
    const by = this.gizmoAt.matrix.clone().multiply(this.from);
    for (const [piece, was] of this.held ?? []) {
      const to = new THREE.Matrix4().makeTranslation(piece.outer.position.clone().negate());
      to.multiply(by).multiply(was).decompose(piece.mover.position, piece.mover.quaternion, piece.mover.scale);
    }
    this.cut();
    this.tell('moving');
  }

  // Moves what's selected by a vector, or puts it all back.
  shift(by) {
    this.selected.forEach((piece) => piece.mover.position.add(by));
    this.placeGizmo();
    this.cut();
    this.tell('moved');
  }

  reset() {
    this.pieces.forEach((piece) => piece.goHome());
    this.placeGizmo();
    this.cut();
    this.tell('moved');
  }

  // Cutting through it.

  setSection(change) {
    const { on, axis } = this.section;
    Object.assign(this.section, change);
    const { section, camera, controls } = this;
    if (section.on && (!on || section.axis !== axis)) {
      // What is taken away is what's nearer the eye, so that the cut shows.
      section.flip = camera.position[section.axis] < controls.target[section.axis];
    }
    this.cut();
  }

  // Where along its axis the section is, and the range it may be in.
  sectionRange() {
    const box = this.bounds();
    const { axis } = this.section;
    return box.isEmpty() ? [0, 0] : [box.min[axis], box.max[axis]];
  }

  // Clips the pieces at the section, and closes each where it is cut: the
  // cut face is drawn wherever more backs than fronts of the piece are.
  cut() {
    this.caps.traverse((part) => part.material?.dispose());
    this.caps.children.filter((part) => part.isLineSegments).forEach((part) => part.geometry.dispose());
    this.caps.clear();
    const { on, axis, at, flip } = this.section;
    const planes = on ? [this.plane] : [];
    if (on) {
      const [low, high] = this.sectionRange();
      const value = low + at * (high - low);
      const normal = new THREE.Vector3();
      normal[axis] = flip ? 1 : -1;
      // Just off the middle, so that it isn't in a face of the pieces.
      this.plane.set(normal, -normal[axis] * (value + 1.7e-4));
      this.sectionAt = value;
    }
    for (const piece of this.pieces) {
      piece.material.clippingPlanes = planes;
      piece.lineMaterial.clippingPlanes = planes;
    }
    if (on) this.shown().forEach((piece, i) => this.cap(piece, i));
    this.tell('section');
    this.redraw();
  }

  cap(piece, i) {
    const box = piece.bounds();
    if (!box.intersectsPlane(this.plane)) return;
    const count = (side, op) => {
      const material = new THREE.MeshBasicMaterial({
        side,
        clippingPlanes: [this.plane],
        colorWrite: false,
        depthWrite: false,
        depthTest: false,
        stencilWrite: true,
        stencilFunc: THREE.AlwaysStencilFunc,
        stencilFail: op,
        stencilZFail: op,
        stencilZPass: op,
      });
      const mesh = new THREE.Mesh(piece.geometry, material);
      mesh.matrixAutoUpdate = false;
      mesh.matrix.copy(piece.mesh.matrixWorld);
      // After every piece, and before the next piece's cut.
      mesh.renderOrder = 10 + i;
      return mesh;
    };
    const size = 2 * box.getSize(new THREE.Vector3()).length();
    const face = new THREE.Mesh(
      (this.square ??= new THREE.PlaneGeometry(1, 1)),
      new THREE.MeshBasicMaterial({
        color: piece.color.clone().lerp(new THREE.Color(0xc0392b), 0.18).multiplyScalar(0.8),
        side: THREE.DoubleSide,
        stencilWrite: true,
        stencilRef: 0,
        stencilFunc: THREE.NotEqualStencilFunc,
        stencilFail: THREE.ZeroStencilOp,
        stencilZFail: THREE.ZeroStencilOp,
        stencilZPass: THREE.ZeroStencilOp,
      }),
    );
    face.scale.setScalar(size);
    this.plane.projectPoint(box.getCenter(new THREE.Vector3()), face.position);
    face.quaternion.setFromUnitVectors(Z, this.plane.normal);
    face.renderOrder = 10 + i + 0.5;
    this.caps.add(count(THREE.BackSide, THREE.IncrementWrapStencilOp));
    this.caps.add(count(THREE.FrontSide, THREE.DecrementWrapStencilOp));
    this.caps.add(face, this.outline(piece));
  }

  // The lines where the section cuts a piece's triangles.
  outline(piece) {
    const { array } = piece.geometry.attributes.position;
    const e = piece.mesh.matrixWorld.elements;
    const { normal: n, constant } = this.plane;
    const points = [];
    const at = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
    const far = [0, 0, 0];
    // The plane, in the piece's own coordinates.
    const local = [0, 4, 8].map((c) => n.x * e[c] + n.y * e[c + 1] + n.z * e[c + 2]);
    const offset = n.x * e[12] + n.y * e[13] + n.z * e[14] + constant;
    for (let i = 0; i < array.length; i += 9) {
      for (let j = 0; j < 3; j++) {
        const k = i + 3 * j;
        far[j] = local[0] * array[k] + local[1] * array[k + 1] + local[2] * array[k + 2] + offset;
      }
      if (far[0] > 0 === far[1] > 0 && far[1] > 0 === far[2] > 0) continue;
      for (let j = 0; j < 3; j++) at[j].fromArray(array, i + 3 * j);
      for (let j = 0; j < 3; j++) {
        const k = (j + 1) % 3;
        if (far[j] > 0 !== far[k] > 0) points.push(at[j].clone().lerp(at[k], far[j] / (far[j] - far[k])));
      }
    }
    const geometry = new THREE.BufferGeometry().setFromPoints(points);
    const lines = new THREE.LineSegments(geometry, new THREE.LineBasicMaterial({ color: 0x101014 }));
    lines.matrixAutoUpdate = false;
    // A hair to the side that is seen, so that the cut face doesn't hide it.
    lines.matrix.makeTranslation(n.clone().multiplyScalar(-1e-2)).multiply(piece.mesh.matrixWorld);
    lines.renderOrder = 1000;
    return lines;
  }

  // Pointing at it.

  // What is under a point of the canvas: the piece, the place, and the
  // triangle, unless it's the section that is there.
  under(x, y) {
    const { left, top, width, height } = this.canvas.getBoundingClientRect();
    const ray = (this.ray ??= new THREE.Raycaster());
    ray.setFromCamera(new THREE.Vector2((2 * (x - left)) / width - 1, 1 - (2 * (y - top)) / height), this.camera);
    const meshes = this.shown().map((piece) => piece.mesh);
    const kept = (hit) => !this.section.on || this.plane.distanceToPoint(hit.point) >= 0;
    const hit = ray.intersectObjects(meshes, false).find(kept);
    if (!hit) return null;
    const { piece } = hit.object;
    const triangle = Math.floor(hit.faceIndex);
    const normal = hit.face.normal.clone().transformDirection(piece.mesh.matrixWorld);
    // A back is only seen through the section: the cut is in front of it.
    if (this.section.on && normal.dot(ray.ray.direction) > 0) {
      const at = ray.ray.intersectPlane(this.plane, new THREE.Vector3());
      if (at) return { piece, at, normal: this.plane.normal.clone().negate(), cut: true };
    }
    return { piece, at: hit.point, normal, triangle };
  }

  // A corner, an edge or a face there, to measure: the smallest that's near.
  pickAt(x, y) {
    const hit = this.under(x, y);
    if (!hit) return null;
    const { piece } = hit;
    if (hit.cut) return { kind: 'point', piece, at: hit.at };
    const matrix = piece.mesh.matrixWorld;
    const p = hit.at.clone().applyMatrix4(matrix.clone().invert());
    const pixel = (this.camera.top - this.camera.bottom) / this.camera.zoom / this.home.clientHeight;
    let best = null;
    for (const edge of piece.edges) {
      const at = nearest(edge, p);
      const far = at.distanceTo(p);
      if (far < NEAR * pixel && (!best || far < best.far)) best = { edge, at, far };
    }
    if (!best) return this.face(piece, hit);
    const edge = moved(best.edge, matrix);
    const corner = [edge.from, edge.to].find((end) => end.distanceTo(hit.at) < NEAR * pixel);
    if (corner) return { kind: 'point', piece, at: corner.clone() };
    return { kind: 'edge', piece, edge, at: best.at.applyMatrix4(matrix) };
  }

  face(piece, hit) {
    const { faces, positions } = piece.shape;
    const id = faces[hit.triangle];
    const corners = [];
    let area = 0;
    let flat = true;
    const own = hit.normal.clone().transformDirection(piece.mesh.matrixWorld.clone().invert());
    const [a, b, c] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
    for (let i = 0; i < faces.length; i++) {
      if (faces[i] !== id) continue;
      [a, b, c].forEach((v, j) => v.fromArray(positions, 9 * i + 3 * j));
      for (const v of [a, b, c]) corners.push(...v);
      const crossed = b.clone().sub(a).cross(c.clone().sub(a));
      const twice = crossed.length();
      area += twice / 2;
      if (twice > 1e-9 && crossed.dot(own) / twice < 1 - 1e-7) flat = false;
    }
    return { kind: 'face', piece, at: hit.at, normal: hit.normal, area, flat, corners };
  }

  // Draws a pick over everything else.
  mark(pick, color) {
    const material = { color, depthTest: false, transparent: true };
    const group = new THREE.Group();
    if (pick.kind === 'face') {
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute('position', new THREE.Float32BufferAttribute(pick.corners, 3));
      const mesh = new THREE.Mesh(geometry, new THREE.MeshBasicMaterial({ ...material, opacity: 0.35, side: THREE.DoubleSide }));
      mesh.matrixAutoUpdate = false;
      mesh.matrix.copy(pick.piece.mesh.matrixWorld);
      group.add(mesh);
    } else if (pick.kind === 'edge') {
      const geometry = new THREE.BufferGeometry().setFromPoints(along(pick.edge));
      group.add(new THREE.Line(geometry, new THREE.LineBasicMaterial(material)));
    }
    if (pick.kind !== 'face') {
      const at = pick.edge?.center ?? pick.at;
      const geometry = new THREE.BufferGeometry().setFromPoints([at]);
      group.add(new THREE.Points(geometry, new THREE.PointsMaterial({ ...material, size: 8, sizeAttenuation: false })));
    }
    group.traverse((part) => (part.renderOrder = 2000));
    return group;
  }

  drawOverlay() {
    this.overlay.traverse((part) => {
      part.geometry?.dispose();
      part.material?.dispose();
    });
    this.overlay.clear();
    if (this.hovered) this.overlay.add(this.mark(this.hovered, 0xff8c1a));
    this.picks.forEach((pick) => this.overlay.add(this.mark(pick, PICKED)));
    if (this.found) {
      const geometry = new THREE.BufferGeometry().setFromPoints([this.found.from, this.found.to]);
      const line = new THREE.Line(geometry, new THREE.LineBasicMaterial({ color: 0xd6336c, depthTest: false, transparent: true }));
      line.renderOrder = 2001;
      this.overlay.add(line);
    }
    this.redraw();
  }

  hover(pick) {
    if (!pick && !this.hovered) return;
    this.hovered = pick;
    this.drawOverlay();
  }

  // Measures one pick, or between two.
  measure(picks) {
    this.picks = picks;
    this.found = picks.length === 2 ? between(...picks) : null;
    this.drawOverlay();
    this.tell('measured');
  }

  measured() {
    return this.found?.rows ?? (this.picks[0] ? describe(this.picks[0]) : []);
  }

  placeLabel() {
    this.label.hidden = !this.found;
    if (!this.found) return;
    const at = this.found.from.clone().lerp(this.found.to, 0.5).project(this.camera);
    this.label.textContent = this.found.rows[0][1];
    this.label.style.left = `${((at.x + 1) / 2) * this.home.clientWidth}px`;
    this.label.style.top = `${((1 - at.y) / 2) * this.home.clientHeight}px`;
  }

  pointer() {
    let down = null;
    this.canvas.addEventListener('pointerdown', (event) => {
      down = [event.clientX, event.clientY];
      this.hover(null);
    });
    this.canvas.addEventListener('pointerup', (event) => {
      if (!down || event.button !== 0) return;
      const still = Math.hypot(event.clientX - down[0], event.clientY - down[1]) < 4;
      down = null;
      if (still && !this.gizmo.dragging && !this.gizmo.axis) this.click(event);
    });
    this.canvas.addEventListener('pointerleave', () => this.hover(null));
    this.canvas.addEventListener('pointermove', (event) => {
      if (this.tool !== 'measure' || event.buttons || this.looking) return;
      this.looking = requestAnimationFrame(() => {
        this.looking = null;
        if (this.tool === 'measure') this.hover(this.pickAt(event.clientX, event.clientY));
      });
    });
    this.canvas.addEventListener('dblclick', (event) => {
      const hit = this.under(event.clientX, event.clientY);
      if (hit && this.tool !== 'measure') this.fit(null, [hit.piece]);
    });
  }

  click(event) {
    if (this.tool === 'measure') {
      const pick = this.pickAt(event.clientX, event.clientY);
      if (!pick) this.measure([]);
      else this.measure(this.picks.length === 1 ? [this.picks[0], pick] : [pick]);
      return;
    }
    const piece = this.under(event.clientX, event.clientY)?.piece;
    const add = event.shiftKey || event.ctrlKey || event.metaKey;
    if (!piece) {
      if (!add) this.select([]);
    } else if (!add) this.select([piece]);
    else if (this.selected.has(piece)) this.select([...this.selected].filter((other) => other !== piece));
    else this.select([...this.selected, piece]);
  }
}
