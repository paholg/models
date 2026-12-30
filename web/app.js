// The page: what project is shown, with what parameters, and what is done
// with it. The address after # says all of that, so a link leads back to it.

import * as THREE from 'three';
import { Cancelled, Pool } from './pool.js';
import { Form } from './params.js';
import { mm } from './geometry.js';
import { Viewer } from './viewer.js';

const $ = (selector) => document.querySelector(selector);
const $$ = (selector) => [...document.querySelectorAll(selector)];
const el = (tag, props = {}, ...children) => {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
};

let pool;
let projects = [];
let project;
let params = {};
// What the project makes of the parameters: its objects, views and plates.
let design;
// The name of the object or view that is shown.
let shown;
// Each object as it was drawn, a promise of it by name: for this build of the
// code and these parameters. `last` has those of the build before.
let drawings = new Map();
let last = null;
let pinned = null;
// Goes up whenever what is wanted changes, so that what comes late is dropped.
let turn = 0;
// Whether the server that builds and opens things is there: not on a static
// host.
let server = null;

const viewer = new Viewer($('#view'));
const form = new Form($('#params'), (values) => {
  params = values;
  replan({ keep: true });
});

const text = () => (Object.keys(params).length ? JSON.stringify(params) : '');

function status(said, bad = false) {
  $('#status').textContent = said;
  $('#status').classList.toggle('bad', bad);
}

// Runs what a person asked for, and says what goes wrong. What was cancelled
// went wrong for no one.
async function attempt(what, where = status) {
  try {
    await what();
  } catch (error) {
    if (!(error instanceof Cancelled)) where(error.message, true);
  }
}

// Drawing.

function drawing(name) {
  if (!drawings.has(name)) {
    const wanted = pool.run('draw', [project.name, text(), '', [name], ['scene', 'drawn', 'pieces'], {}]);
    const made = wanted.then(({ value, seconds }) => {
      const file = (kind) => value.files.find((file) => file.name === `${name}.${kind}`).bytes;
      return { shapes: value.scenes[0].shapes, drawn: file('drawn'), pieces: file('pieces'), seconds };
    });
    drawings.set(name, made);
    // A failure isn't kept: it is tried again when it's next wanted.
    made.catch(() => drawings.get(name) === made && drawings.delete(name));
  }
  return drawings.get(name);
}

// What was drawn of some objects, as the module takes it back.
async function drawn(names) {
  const made = await Promise.all(names.map(async (name) => [name, (await drawing(name)).drawn]));
  return Object.fromEntries(made);
}

const everything = () => design.objects.map((object) => object.name);
const matrix = (numbers) => new THREE.Matrix4().fromArray(numbers);

async function refresh({ keep = false } = {}) {
  const mine = ++turn;
  const name = shown;
  const start = performance.now();
  $('#view').classList.add('stale');
  status(`Drawing ${name}…`);
  await attempt(async () => {
    const view = design.views.find((view) => view.name === name);
    let shapes;
    if (view) {
      const parts = await drawn(view.uses);
      const { value } = await pool.run('draw', [project.name, text(), '', [name], ['scene'], parts]);
      shapes = value.scenes.find((scene) => scene.name === name).shapes;
    } else {
      ({ shapes } = await drawing(name));
    }
    if (mine !== turn) return;
    const place = !view && $('#printed').checked ? 'place' : 'at';
    viewer.show(shapes.map((shape) => ({ ...shape, matrix: matrix(shape[place]) })), keep);
    showing = 'design';
    $('#changes').replaceChildren();
    $('#view').classList.remove('stale');
    const triangles = shapes.reduce((sum, shape) => sum + shape.faces.length, 0);
    const seconds = ((performance.now() - start) / 1000).toFixed(1);
    status(`${name}: ${shapes.length} pieces, ${triangles.toLocaleString()} triangles, ${seconds} s`);
  });
}

// Asks the project again what it makes, because its parameters or its code
// changed, and draws what is shown again.
function replan({ keep = false } = {}) {
  pool.cancel();
  turn++;
  drawings = new Map();
  $('#checks').replaceChildren();
  $('#defaults').hidden = !Object.keys(params).length;
  const planned = JSON.parse(pool.here.design(project.name, text(), ''));
  const { invalid } = planned;
  const told = form.refuse(invalid);
  $('#refused').textContent = invalid && !told ? [invalid.field, invalid.why].filter(Boolean).join(': ') : '';
  save();
  if (invalid) {
    $('#view').classList.add('stale');
    status('These parameters can’t be made.');
    enable(false);
    return;
  }
  enable(true);
  design = planned;
  if (![...design.views, ...design.objects].some((made) => made.name === shown)) {
    shown = (design.views[0] ?? design.objects[0]).name;
    save();
  }
  listShown();
  listTuning();
  listExports();
  refresh({ keep });
}

function enable(on) {
  $$('#exports button, #compare button, #check').forEach((button) => (button.disabled = !on));
}

// The address.

function save() {
  const query = new URLSearchParams();
  if (shown) query.set('show', shown);
  if (text()) query.set('params', text());
  history.replaceState(null, '', `#${project.name}?${query}`);
}

function load() {
  const [name, query = ''] = location.hash.slice(1).split('?');
  const asked = new URLSearchParams(query);
  const known = projects.find((known) => known.name === decodeURIComponent(name));
  let values = {};
  try {
    values = JSON.parse(asked.get('params') || '{}');
  } catch {
    // A mangled link still leads to its project.
  }
  open(known ?? projects[0], known ? values : {}, asked.get('show'));
}

function open(next, values = {}, show = null) {
  const other = next !== project;
  project = next;
  params = values;
  shown = show;
  if (other) [last, pinned] = [null, null];
  document.title = `${project.name} · Models`;
  $('#project').value = project.name;
  $('#about').textContent = project.description;
  form.show(project.schema, params);
  listCompare();
  replan();
}

// The lists beside the view.

function listShown() {
  const option = ({ name }) => el('option', { value: name, textContent: name, selected: name === shown });
  const group = (label, all) => (all.length ? [el('optgroup', { label }, ...all.map(option))] : []);
  $('#show').replaceChildren(...group('Views', design.views), ...group('Objects', design.objects));
  const made = [...design.views, ...design.objects].find(({ name }) => name === shown);
  $('#show-about').textContent = made.description;
  $('#printed').disabled = design.views.includes(made);
}

function listTuning() {
  const all = [...design.tuning, ...design.objects.flatMap((object) => object.tuning)];
  const once = [...new Map(all.map((one) => [JSON.stringify(one), one])).values()];
  $('#tuning').hidden = !once.length;
  const rows = once.flatMap(({ name, value, why }) => [
    el('dt', { textContent: `${name} = ${value}` }),
    el('dd', { textContent: why }),
  ]);
  $('#tuning').replaceChildren(el('h2', { textContent: 'Set by hand before printing' }), el('dl', {}, ...rows));
}

function listPieces() {
  const groups = new Map();
  for (const piece of viewer.pieces) {
    const { parent } = piece.shape;
    groups.set(parent, [...(groups.get(parent) ?? []), piece]);
  }
  const row = (label, pieces, color) => {
    const seen = el('input', { type: 'checkbox', checked: pieces.some((piece) => piece.outer.visible), ariaLabel: `Show ${label}` });
    seen.onchange = () => viewer.hide(pieces, !seen.checked);
    const pick = el('button', { textContent: label, title: `${label}\nDouble-click shows it alone` });
    pick.ariaPressed = pieces.every((piece) => viewer.selected.has(piece));
    pick.onclick = (event) => viewer.select(event.shiftKey || event.ctrlKey ? [...viewer.selected, ...pieces] : pieces);
    pick.ondblclick = () => {
      viewer.hide(viewer.pieces, true);
      viewer.hide(pieces, false);
      viewer.fit();
    };
    const line = el('div', { className: 'piece' }, seen);
    if (color) line.append(el('i', { style: `background:#${color.getHexString()}` }));
    line.append(pick);
    return line;
  };
  $('#pieces').replaceChildren(
    ...[...groups].flatMap(([parent, pieces]) => {
      const rows = pieces.map((piece) => row(piece.name, [piece], piece.color));
      return parent ? [el('div', { className: 'group' }, row(parent, pieces), el('div', {}, ...rows))] : rows;
    }),
  );
}

function listMoved() {
  $('#home').hidden = viewer.pieces.every((piece) => piece.isHome);
  const [piece] = viewer.selected;
  const by = piece?.mover.position.clone().sub(piece.home);
  const moved = piece && !piece.isHome;
  $('#moved').textContent = moved ? `${piece.name}: moved ${by.toArray().map((v) => v.toFixed(2)).join(', ')} mm` : '';
}

// Exporting.

function download(name, bytes) {
  const link = el('a', { href: URL.createObjectURL(new Blob([bytes])), download: name });
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60e3);
}

async function post(path, query, body) {
  const reply = await fetch(`api/${path}?${new URLSearchParams(query)}`, { method: 'POST', body });
  if (!reply.ok) throw new Error(await reply.text());
  return reply.json();
}

// One of the project's files: `all.3mf`, or an object's or a view's.
async function make(file) {
  const kind = file.split('.').pop();
  const name = file.slice(0, -kind.length - 1);
  const view = design.views.find((view) => view.name === name);
  const plates = file === 'all.3mf';
  const uses = plates ? everything() : (view?.uses ?? [name]);
  const parts = await drawn(uses);
  const want = kind === 'step' ? 'step' : 'orca';
  const { value } = await pool.run('draw', [project.name, text(), '', plates ? [] : [name], [want], parts]);
  const made = value.files.find((made) => made.name === file);
  if (!made) throw new Error(`${project.name} makes no ${file}`);
  return { bytes: made.bytes, warnings: JSON.parse(value.report).warnings };
}

function listExports() {
  const said = (what, bad) => {
    $('#exported').textContent = what;
    $('#exported').classList.toggle('problem', !!bad);
  };
  said('');
  const button = (label, title, file, done) => {
    const button = el('button', { textContent: label, title });
    button.onclick = () =>
      attempt(async () => {
        said(`Making ${file}…`);
        const { bytes, warnings } = await make(file);
        said([await done(file, bytes), ...warnings].join('\n'));
      }, said);
    return button;
  };
  const saved = async (file, bytes) => {
    download(`${project.name.replaceAll('/', '-')}-${file}`, bytes);
    return `Downloaded ${file}.`;
  };
  const opened = async (file, bytes) => {
    const { path } = await post('open', { project: project.name, name: file }, bytes);
    return `Opened ${path} in OrcaSlicer.`;
  };
  const isView = design.views.some((view) => view.name === shown);
  const files = [];
  if (design.plates.length) files.push(['Plates', 'all.3mf']);
  if (!isView) files.push([shown, `${shown}.3mf`]);
  $('#exports').replaceChildren(
    ...(server ? files.map(([label, file]) => button(`Open ${label} in Orca`, `Write gen/${project.name}/${file} and open it`, file, opened)) : []),
    ...files.map(([label, file]) => button(`${label} 3MF`, 'Download an OrcaSlicer project', file, saved)),
    button(`${shown} STEP`, 'Download a STEP file', `${shown}.step`, saved),
  );
}

// Comparing.

let showing = 'design';
const OPACITY = { common: 0.18, old: 0.35, new: 0.6 };
const GAP = 20;

// Shows what differs between the objects' pieces as they were and as they are:
// `before` gives the first, as `pieces` files by object.
async function compare(label, before) {
  const mine = ++turn;
  $('#view').classList.add('stale');
  status(`Comparing with ${label}…`);
  await attempt(async () => {
    const [olds, news] = await Promise.all([
      before(),
      Promise.all(everything().map(async (name) => [name, (await drawing(name)).pieces])),
    ]);
    const now = new Map(news);
    const names = [...new Set([...now.keys(), ...olds.keys()])];
    const none = new Uint8Array();
    const compared = await Promise.all(
      names.map(async (name) => {
        const args = [olds.get(name) ?? none, now.get(name) ?? none];
        return [name, (await pool.run('compare', args)).value];
      }),
    );
    if (mine !== turn) return;
    // Each object that differs, beside the last.
    const shapes = [];
    const changes = [];
    let x = 0;
    for (const [object, pieces] of compared) {
      const parts = pieces.flatMap(({ piece, parts, why }) => parts.map((part) => ({ ...part, piece, why })));
      if (!parts.some((part) => part.kind !== 'common')) continue;
      const box = new THREE.Box3();
      parts.forEach(({ shape }) => box.union(new THREE.Box3().setFromArray(shape.positions)));
      const to = new THREE.Matrix4().makeTranslation(x - box.min.x, 0, 0);
      x += box.max.x - box.min.x + GAP;
      for (const { kind, shape, piece } of parts) {
        shapes.push({ ...shape, name: `${piece} ${kind}`, parent: object, matrix: to, opacity: OPACITY[kind] });
      }
      for (const { piece, parts, why } of pieces) {
        const kinds = parts.map((part) => part.kind).filter((kind) => kind !== 'common');
        if (kinds.length) changes.push({ object, piece, kinds, why });
      }
    }
    $('#view').classList.remove('stale');
    if (!shapes.length) {
      status(`Nothing differs from ${label}.`);
      return;
    }
    viewer.show(shapes, false);
    showing = 'diff';
    status(`Green is what ${label} hasn’t got, red what it had, and gray what stays.`);
    $('#changes').replaceChildren(
      ...changes.map(({ object, piece, kinds, why }) => {
        const button = el('button', { title: why ?? '' }, `${object} / ${piece}: `);
        kinds.forEach((kind, i) => {
          const good = kind === 'added' || kind === 'new';
          button.append(i ? ', ' : '', el('span', { className: good ? 'added' : 'removed', textContent: kind }));
        });
        if (why) button.append(' (whole: they couldn’t be cut from each other)');
        button.onclick = () => {
          const of = (one) => one.shape.parent === object && one.name.startsWith(`${piece} `);
          const differs = viewer.pieces.filter((one) => of(one) && !one.name.endsWith(' common'));
          viewer.select(differs);
          viewer.fit(null, differs);
        };
        return el('li', {}, button);
      }),
    );
  });
  listCompare();
}

// The `pieces` files of what some drawings hold: those that were finished.
async function pieces(drawings) {
  const all = await Promise.allSettled([...drawings].map(async ([name, made]) => [name, (await made).pieces]));
  return new Map(all.filter((one) => one.status === 'fulfilled').map((one) => one.value));
}

async function asOf(commit) {
  const { files } = await post('old', { project: project.name, commit });
  const load = async (file) => {
    const reply = await fetch(`old/${project.name}/${encodeURIComponent(file)}`);
    return [file.replace(/\.pieces$/, ''), new Uint8Array(await reply.arrayBuffer())];
  };
  return new Map(await Promise.all(files.map(load)));
}

function listCompare() {
  const button = (label, title, onclick) => el('button', { textContent: label, title, onclick });
  const all = [];
  if (server) {
    all.push(button('vs HEAD', 'What the working tree changes, against HEAD’s defaults', () => compare('HEAD', () => asOf('HEAD'))));
    all.push(
      button('vs commit…', 'Against another commit’s defaults', () => {
        const commit = prompt('Which commit?', 'HEAD~1');
        if (commit) compare(commit, () => asOf(commit));
      }),
    );
  }
  if (last) all.push(button('vs last build', 'What the last change to the code did', () => compare('the last build', async () => last)));
  all.push(
    button('Pin', 'Keep this to compare with, and then change the parameters', () =>
      attempt(async () => {
        status('Drawing everything to pin…');
        await Promise.all(everything().map(drawing));
        pinned = await pieces(drawings);
        listCompare();
        status('Pinned. Change something, and compare with it.');
      }),
    ),
  );
  if (pinned) all.push(button('vs pin', 'What changed since it was pinned', () => compare('the pin', async () => pinned)));
  if (showing === 'diff') all.push(button('Back', 'Back to the design', () => refresh()));
  $('#compare').replaceChildren(...all);
}

// Checking.

async function check() {
  const list = $('#checks');
  const said = (what, bad) => list.replaceChildren(el('li', { textContent: what, className: bad ? 'problem' : 'quiet' }));
  const mine = turn;
  await attempt(async () => {
    said('Checking…');
    const view = design.views.find((view) => view.name === shown);
    const parts = await drawn(view?.uses ?? [shown]);
    const want = view ? ['fits'] : ['audit', 'printing'];
    const { value } = await pool.run('draw', [project.name, text(), '', [shown], want, parts]);
    if (mine !== turn) return;
    const report = JSON.parse(value.report);
    const item = (label, at) => {
      const button = el('button', { textContent: label, disabled: !at });
      button.onclick = () => viewer.look(new THREE.Vector3(...at), new THREE.Vector3(-1, -1.4, 1.1), 8);
      return el('li', {}, button);
    };
    const fits = report.fits.map(({ pieces, gap, overlap, at }) =>
      item(`${pieces.join(' / ')}: ${overlap ? 'overlap' : `${mm(gap)} apart`}`, at),
    );
    const printed = report.printed.map(({ piece, bed, overhang }) =>
      item(`${piece}: ${bed.toFixed(0)} mm² on the bed, ${overhang.toFixed(1)} mm² overhanging`),
    );
    const spots = report.spots.map(({ said, at }) => item(said, at));
    if (!view) spots.unshift(el('li', { textContent: `${report.spots.length} sharp edges or slivers, ${report.skipped} skipped on purpose`, className: 'quiet' }));
    list.replaceChildren(...spots, ...fits, ...printed);
    if (!list.children.length) said('Nothing to report.');
  }, said);
}

// What the page's controls do.

$('#project').onchange = () => open(projects.find((one) => one.name === $('#project').value));
$('#show').onchange = () => {
  shown = $('#show').value;
  save();
  listShown();
  listExports();
  $('#checks').replaceChildren();
  refresh();
};
$('#printed').onchange = () => refresh();
$('#params').onsubmit = (event) => event.preventDefault();
$('#defaults').onclick = () => open(project, {}, shown);
$('#check').onclick = check;
$('#all').onclick = () => viewer.hide(viewer.pieces, false);
$('#home').onclick = () => viewer.reset();
$('#explode').oninput = () => viewer.explode($('#explode').valueAsNumber);

const views = Object.fromEntries($$('[data-from]').map((button) => [button.dataset.from, button]));
for (const [from, button] of Object.entries(views)) {
  button.onclick = () => viewer.fit(from === 'fit' ? null : from.split(',').map(Number));
}
$$('[data-tool]').forEach((button) => (button.onclick = () => viewer.use(button.dataset.tool)));
viewer.addEventListener('tool', () => {
  $$('[data-tool]').forEach((button) => (button.ariaPressed = button.dataset.tool === viewer.tool));
  $('#measured').hidden = viewer.tool !== 'measure';
});
viewer.use('select');

$('#section').onchange = () => viewer.setSection({ on: $('#section').checked });
$('#section-at').oninput = () => viewer.setSection({ at: $('#section-at').valueAsNumber });
$('#section-mm').onchange = () => {
  const [low, high] = viewer.sectionRange();
  const at = ($('#section-mm').valueAsNumber - low) / (high - low);
  if (Number.isFinite(at)) viewer.setSection({ at: Math.min(1, Math.max(0, at)) });
};
$('#flip').onclick = () => viewer.setSection({ flip: !viewer.section.flip });
$$('[data-axis]').forEach((button) => (button.onclick = () => viewer.setSection({ axis: button.dataset.axis })));
viewer.addEventListener('section', () => {
  const { on, axis, at } = viewer.section;
  $('#section').checked = on;
  $('#section-tools').hidden = !on;
  $('#section-at').value = at;
  if (on) $('#section-mm').value = viewer.sectionAt.toFixed(2);
  $$('[data-axis]').forEach((button) => (button.ariaPressed = button.dataset.axis === axis));
});
viewer.cut();

viewer.addEventListener('measured', () => {
  const rows = viewer.measured().flatMap(([name, value]) => [el('dt', { textContent: name }), el('dd', { textContent: value })]);
  $('#measure-rows').replaceChildren(...rows);
});
viewer.addEventListener('pieces', () => {
  listPieces();
  listMoved();
});
viewer.addEventListener('selected', () => {
  listPieces();
  listMoved();
});
viewer.addEventListener('moving', listMoved);
viewer.addEventListener('moved', listMoved);

document.addEventListener('keydown', (event) => {
  if (event.target.matches('input:not([type=checkbox], [type=range]), select') || event.ctrlKey || event.metaKey || event.altKey) return;
  const tool = { s: 'select', g: 'move', r: 'turn', m: 'measure', Escape: 'select' }[event.key];
  if (tool) viewer.use(tool);
  else if (event.key === 'f') viewer.fit(null, [...viewer.selected]);
  else if (event.key === 'x') viewer.setSection({ on: !viewer.section.on });
  else if (event.key === 'h' && viewer.selected.size) viewer.hide([...viewer.selected], true);
});
window.addEventListener('hashchange', load);

// Starting, and following the server's news.

async function fonts() {
  const names = await (await fetch('fonts/index.json')).json();
  return Promise.all(names.map(async (name) => new Uint8Array(await (await fetch(`fonts/${encodeURIComponent(name)}`)).arrayBuffer())));
}

// Loads a build of the module, and draws with it what is shown.
async function use(build) {
  const url = (name) => new URL(`wasm/${build ? `${build}/` : ''}${name}`, location.href).href;
  const [loaded] = await Promise.all([Pool.load({ glue: url('web.js'), wasm: url('web_bg.wasm') }, await fonts())]);
  const before = pool;
  if (before) last = await pieces([...drawings]);
  pool = loaded;
  before?.close();
  projects = JSON.parse(pool.here.projects());
  $('#project').replaceChildren(...projects.map(({ name }) => el('option', { value: name, textContent: name })));
  const same = before && projects.find((one) => one.name === project.name);
  if (!same) {
    load();
    return;
  }
  project = same;
  $('#project').value = project.name;
  $('#about').textContent = project.description;
  form.show(project.schema, params);
  listCompare();
  replan({ keep: true });
}

async function ask(since) {
  const reply = await fetch(`api/news?since=${since}`);
  if (!reply.ok) throw new Error(`the server said ${reply.status}`);
  return reply.json();
}

async function follow(news) {
  const { page } = news;
  let build = 0;
  for (;;) {
    if (news.page !== page) {
      // The page's own code changed. Everything but the way it is looked at
      // is in the address.
      sessionStorage.setItem('view', JSON.stringify(viewer.view()));
      location.reload();
      return;
    }
    if (news.error) status(news.error, true);
    else if (news.building) status('Building…');
    else if (news.build && news.build !== build) {
      build = news.build;
      await attempt(() => use(build));
    }
    for (let next = null; !next; ) {
      try {
        next = await ask(news.version);
      } catch {
        status('The server is gone. This goes on when it is back.', true);
        await new Promise((done) => setTimeout(done, 1000));
      }
      if (next) news = next;
    }
  }
}

const kept = sessionStorage.getItem('view');
if (kept) {
  sessionStorage.removeItem('view');
  viewer.addEventListener('pieces', () => viewer.restore(JSON.parse(kept)), { once: true });
}

status('Loading…');
server = await ask(0).catch(() => null);
if (server) follow(server);
else attempt(() => use(null));
