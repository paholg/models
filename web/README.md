# The models' page

A page that draws, shows, compares and exports the projects in a browser. It
is a proof of concept of a replacement for `f`, for the projects of
`crates/generator`. The G-code scripts still need `f`.

* `just web` serves the page at <http://localhost:8790>, and rebuilds it as
  the sources change.
* `just web-solidcraft` does the same, and adds a button that opens what is
  shown in [SolidCraft](https://solidcraft.io).
* `just web-dist` writes the page to `dist/web`, for any static host.

## Parts

* `crates/web` compiles the generator and brepkit to wasm.
* `crates/serve` is the local server. It builds the wasm module, writes files
  to `gen/`, opens them in OrcaSlicer, and builds the module as of another
  commit. It listens only on this computer, and takes orders only from its own
  page.
* `app.js` is the page. The address after `#` holds the project, what is
  shown and the parameters, so an address can be shared.
* `pool.js` and `worker.js` run wasm modules in workers. Each object is drawn
  in a worker of its own, and what one worker drew is handed to the next that
  needs it, for a view or a plate.
* `viewer.js` and `geometry.js` show, move, cut and measure the pieces, with
  [three.js](https://threejs.org).
* `params.js` makes a form from a project's JSON Schema.

Without the server, the page leaves out what needs it: opening in OrcaSlicer
and SolidCraft, and comparing with commits.

## Keys

S, G, R and M pick the tool: select, move, turn and measure. F fits the view,
X turns the section on and off, H hides what is picked, and Escape goes back
to selecting.

## What the spike found

* **Speed.** The generator and brepkit compile to wasm unchanged, and draw at
  about native speed. The slowest project, `blood-on-the-clocktower-ghost`,
  takes 22 s natively and 22 to 24 s in 8 workers. Most take under 3 s.
* **Hot reload.** An edit to a project shows in about 3 s, with the `web`
  cargo profile. A `release` build takes 18 s after the same edit.
* **Same results, but not the same bytes.** Wasm's sines differ from glibc's
  in their last digits. Of 65 objects compared, 58 have the same STEP
  structure with numbers within 1e-9, and 7 come out with slightly other
  edges. The plates' 3MFs have identical settings, the same bounds, and
  volumes within 0.02%. A comparison of a native drawing with a wasm one shows
  false differences, so the page always draws both sides of one in wasm.
* **Comparing.** Cutting a piece from itself changed can take minutes, for
  intricate pieces. The page gives each piece 15 s, and then shows the old and
  the new one whole, over each other.
* **Threads.** A pool of workers with a module each needs no shared memory, so
  the page works on hosts such as GitHub Pages that can't set the headers
  shared memory needs.
* **SolidCraft as a library: no.** Its viewport crates take buffers that are
  already packed for its GPU pipelines, and the code that packs them is in the
  app's own UI crate. The workspace also patches wgpu and vendors egui.
* **SolidCraft as an app: yes, beside the page.** Its web app can be hosted
  with the page and opens a project's STEP files with every piece named. It is
  a 300 MB wasm file, 108 MB gzipped, so it is too large for the public page:
  GitHub refuses files over 100 MB.
* **Size.** The public page is 18 MB, of which the wasm module is 14 MB, or
  5.3 MB gzipped. Link-time optimization saves only 2% more.

## Before it is public

* brepkit is AGPL, so the page has to offer the source of what it runs. The
  link at the bottom of the left panel should name the commit it was built
  from.
* `games/fox-in-the-forest/logo.svg` isn't licensed for others to
  distribute, and the card trays of `feast-for-odin` are CC BY-NC-SA. Both are
  compiled into the module, so a public build needs a way to leave projects
  out.
* The fonts' license files should go beside them.
* The 3MF files name OrcaSlicer settings for a Snapmaker U1. The printer form
  changes the bed and the tool heads, and there are STL files for other
  slicers, but no other printer has been tried.
