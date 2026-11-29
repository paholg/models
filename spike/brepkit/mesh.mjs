// What a hosted page would ship and hand a slicer: the kernel's size, how
// long it takes to start, and whether the box's panels mesh watertight.
//
//     node mesh.mjs

import fs from 'node:fs';
import { execSync } from 'node:child_process';
import { CardBox } from './cardbox.mjs';

const wasm = 'node_modules/brepkit-wasm/brepkit_wasm_bg.wasm';
const raw = fs.statSync(wasm).size;
const brotli = Number(execSync(`brotli -q 11 -c ${wasm} | wc -c`).toString());
const gzip = Number(execSync(`gzip -9 -c ${wasm} | wc -c`).toString());
const mb = (n) => `${(n / 1e6).toFixed(2)} MB`;
console.log(`kernel: ${mb(raw)}, gzip ${mb(gzip)}, brotli ${mb(brotli)}`);

// In a process of its own, so that it's a cold start.
const load = execSync(
  `node -e "const t = performance.now(); new (require('brepkit-wasm').BrepKernel)(); console.log(performance.now() - t)"`,
);
console.log(`compile and start, in Node: ${Number(load).toFixed(0)} ms`);

const box = new CardBox();
for (const panel of CardBox.panels()) box.shell(panel);

let open = 0;
let triangles = 0;
const began = performance.now();
for (const panel of CardBox.panels()) {
  const mesh = box.k.tessellateSolid(box.shell(panel), 0.01);
  const [p, idx] = [mesh.positions, mesh.indices];
  // Weld by position: every edge of a closed mesh is in two triangles, once
  // each way.
  const ids = new Map();
  const id = (i) => {
    const key = `${p[3 * i].toFixed(6)},${p[3 * i + 1].toFixed(6)},${p[3 * i + 2].toFixed(6)}`;
    if (!ids.has(key)) ids.set(key, ids.size);
    return ids.get(key);
  };
  const edges = new Map();
  for (let t = 0; t < idx.length; t += 3) {
    const v = [id(idx[t]), id(idx[t + 1]), id(idx[t + 2])];
    for (let e = 0; e < 3; e++) {
      const [a, b] = [v[e], v[(e + 1) % 3]];
      edges.set(`${a}>${b}`, (edges.get(`${a}>${b}`) ?? 0) + 1);
    }
  }
  let bad = 0;
  for (const [key, n] of edges) {
    const [a, b] = key.split('>');
    if (n !== 1 || edges.get(`${b}>${a}`) !== 1) bad++;
  }
  open += bad;
  triangles += idx.length / 3;
  if (bad) console.log(`  ${panel}: ${bad} of ${edges.size} edges open or doubled`);
}
console.log(`meshes: ${triangles} triangles, ${open} bad edges, ${(performance.now() - began).toFixed(0)} ms`);
fs.mkdirSync('out', { recursive: true });
fs.writeFileSync('out/front.3mf', box.k.export3mf(box.shell('front'), 0.01));
console.log(`3MF of the front panel: ${fs.statSync('out/front.3mf').size} bytes`);
