// Draws the card box at each of reference.py's cases, and sets each panel
// beside build123d's: out/brepkit.json, and a STEP file of each panel.
//
//     node compare.mjs [--split-pocket] [--step] [--quiet] [out/reference-CASES.json]

import fs from 'node:fs';
import pkg from 'brepkit-wasm';
import { CardBox } from './cardbox.mjs';

const flags = new Set(process.argv.slice(2).filter((a) => a.startsWith('--')));
const given = process.argv.slice(2).find((a) => !a.startsWith('--'));
const quiet = flags.has('--quiet');
const options = { fusePocket: !flags.has('--split-pocket') };
const reference = JSON.parse(fs.readFileSync(given ?? 'out/reference.json', 'utf8'));
const kernel = new pkg.BrepKernel();

const results = {};
let bad = 0;
let unmatched = 0;
let total = 0;
let theirs = 0;
for (const [name, ref] of Object.entries(reference)) {
  if (ref.error) {
    // What build123d couldn't draw: say what brepkit makes of it.
    unmatched++;
    let ours = 'draws all its panels';
    try {
      const box = new CardBox(ref.args, options);
      const invalid = CardBox.panels().filter((p) => !box.measure(box.shell(p)).valid);
      if (invalid.length) ours = `draws invalid: ${invalid.join(', ')}`;
    } catch (e) {
      ours = `fails too: ${String(e).split('\n')[0]}`;
    }
    console.log(`\n${name}: build123d fails (${ref.error}); brepkit ${ours}`);
    console.log(`  ${JSON.stringify(ref.args)}`);
    continue;
  }
  const start = performance.now();
  const fallbacks = kernel.meshFallbackCount();
  const box = new CardBox(ref.args, options);
  const panels = {};
  for (const panel of CardBox.panels()) {
    const before = kernel.meshFallbackCount();
    const began = performance.now();
    try {
      const solid = box.shell(panel);
      panels[panel] = {
        ...box.measure(solid),
        ms: performance.now() - began,
        fallbacks: kernel.meshFallbackCount() - before,
      };
      if (flags.has('--step')) {
        const slug = `${name}-${panel}`.replaceAll(' ', '_');
        fs.writeFileSync(`out/${slug}.step`, box.k.exportStep(solid));
      }
    } catch (e) {
      panels[panel] = { error: String(e).split('\n')[0] };
    }
  }
  const seconds = (performance.now() - start) / 1000;
  results[name] = { seconds, panels };

  const lines = [];
  for (const [panel, got] of Object.entries(panels)) {
    const want = ref.panels[panel];
    if (got.error) {
      bad++;
      lines.push(`  ${panel.padEnd(10)}  ERROR ${got.error}`);
      continue;
    }
    const diff = got.volume - want.volume;
    const ok =
      Math.abs(diff) < 1e-6 * want.volume && got.valid && got.solids === 1 && !got.fallbacks;
    if (!ok) bad++;
    if (quiet && ok) continue;
    lines.push(
      [
        `  ${panel.padEnd(10)}`,
        got.volume.toFixed(3).padStart(10),
        want.volume.toFixed(3).padStart(10),
        diff.toExponential(1).padStart(9),
        `${got.faces}/${want.faces}`.padStart(9),
        String(got.valid).padStart(6),
        String(got.solids).padStart(6),
        String(got.fallbacks).padStart(8),
        ok ? '' : '  <<<',
      ].join(' '),
    );
  }
  total += seconds;
  theirs += ref.seconds;
  if (quiet && !lines.length) continue;
  console.log(
    `\n${name}: brepkit ${seconds.toFixed(2)} s, build123d ${ref.seconds.toFixed(2)} s,`,
    `${kernel.meshFallbackCount() - fallbacks} mesh fallbacks`,
  );
  if (quiet) console.log(`  ${JSON.stringify(ref.args)}`);
  console.log('  panel          volume  build123d      diff     faces  valid pieces fallbacks');
  console.log(lines.join('\n'));
}
fs.writeFileSync('out/brepkit.json', JSON.stringify(results, null, 1));
const count = Object.keys(reference).length - unmatched;
console.log(
  `\n${bad} of ${count * CardBox.panels().length} panels wrong, failed or approximated;`,
  `${(total / count).toFixed(2)} s a box, build123d ${(theirs / count).toFixed(2)} s`,
);
