// Writes out/cases.json: N card boxes of random measures, of those the box's
// own checks allow, for reference.py and compare.mjs to draw.
//
//     node sweep.mjs [N] [SEED]

import fs from 'node:fs';
import { CardBox } from './cardbox.mjs';

const [n = 40, seed = 1] = process.argv.slice(2).map(Number);

// mulberry32: seeded, so that a failing case can be drawn again.
let state = seed >>> 0;
function random() {
  state = (state + 0x6d2b79f5) >>> 0;
  let t = state;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}
// To 0.01 mm, as a form would give them; now and then, an end of the range.
const pick = (lo, hi) => {
  const r = random();
  const v = r < 0.08 ? lo : r > 0.92 ? hi : lo + (hi - lo) * random();
  return Math.round(v * 100) / 100;
};

const cases = {};
let tried = 0;
while (Object.keys(cases).length < n) {
  tried++;
  const args = {
    sleeve: [pick(45, 100), pick(60, 130)],
    stack: pick(12, 110),
    margin: [pick(0, 4), pick(0, 4), pick(0, 4)],
    wall_thickness: pick(1.2, 3.6),
    seam_drop: pick(0, 45),
    lid_back_height: pick(13, 35),
    outer_chamfer: pick(0.2, 0.95),
    ease: pick(0.1, 0.5),
    key_width: pick(8, 22),
    key_height: pick(1.5, 4),
  };
  try {
    new CardBox(args);
    cases[`s${seed}-${tried}`] = args;
  } catch (e) {
    if (!(e instanceof RangeError)) throw e;
  }
}
fs.mkdirSync('out', { recursive: true });
fs.writeFileSync('out/cases.json', JSON.stringify(cases, null, 1));
console.log(`${n} cases of ${tried} tried`);
