3D models for a Snapmaker U1 (Extended firmware, 10.0.0.15), drawn in Rust
with brepkit and sliced in OrcaSlicer.

## Layout

* `crates/generator`: the projects, and the code that draws them, lays them
  out on plates and audits them. It does not depend on a CAD kernel or a
  printer: callers pass it a `Kernel` and a `Printer`. The goal is for it to
  run in a browser eventually.
  * `src/projects/`: one project per print. Each project is registered in
    `PROJECTS` in `lib.rs`, and in `crates/catalog`.
  * `src/designs/`: designs shared between projects.
* `crates/kernel-brepkit`: implements `Kernel` with brepkit. It is the only
  AGPL dependency.
* `crates/cli`: the `models` command line. The `Printer` is defined here.
* `crates/page`, `viewer`, `web` and `wire`, and `web/`: a page that draws,
  shows, compares and exports the projects in a browser, as wasm. It is a
  proof of concept: see `web/README.md`. `crates/serve` is its local server.
* `crates/catalog`: the categories and names that the page lists projects by.
* `<scope>/<thing>/`: the files a project includes (SVGs, JSON), and its
  README.
* `python/`: `slice.py`, `spools.py`, and the library the G-code scripts use.
* `gcode/`: scripts that write G-code to `tmp/`.
* `f` (`nix/f.sh`): a TUI to generate, preview and upload. It never starts
  prints.
* `TODO.md`: next steps for each project.
* Scratch output goes in `tmp/`.

## Projects

A project is a type that implements `Project`
(`crates/generator/src/project.rs`). It has a name, a description, its own
parameter type, and a `design` function that turns parameters into a `Design`
without drawing anything. `design` also validates the parameters, and returns
an `Invalid` that names the bad parameter when one fails.

A `Design` holds objects, which are printed, and views, which are only looked
at. Each has a description and a closure that draws it. Settings that can't
be made from code, like a filament's cooling, go in the `tuning` list of an
object or of the design. `f` shows that list as things to set by hand before
printing.

An object is made of one or more `Piece`s. Each piece has its own name, color
and slicer settings, and becomes one part of the object in Orca. A piece also
has two positions, both relative to where it is drawn: `at` is where it sits
in the assembly, and `place` is where it sits on the print bed. Both
positions can move and rotate the piece but never mirror it, so a mirrored
part has to be a separate piece. Give each piece a `parent`, so that CAD
programs can group the pieces.

A `View` does not draw any printed geometry itself. It takes the pieces of
the objects listed in its `uses`, at their `at` positions, arranges them, and
adds anything that isn't printed, like bought hardware. Views are how a
project shows its assemblies. A project with several objects lists `plates`
to lay the objects out for printing.

Each object is drawn on its own thread, with its own kernel, and `design` is
called again on that thread. So keep `design` fast, and create every solid an
object uses through the `Draw` that its closure receives.

### Commands

* `just generate PROJECT` writes the project's Orca projects to
  `gen/PROJECT/`, along with a STEP file of each object and view. **Run it
  after each set of changes to a project.**
* `just generate PROJECT NAME...` writes only the named objects and views,
  and leaves everything else, including the plates, unchanged. Naming a view
  also writes the objects it uses.
* `just models list` prints the project names, and `just models design
  PROJECT` prints the objects and views a project makes. Every `models`
  command takes `--output json` and `--help`.
* `just audit PROJECT [OBJECT]` lists an object's problem spots: edges left
  sharp, and slivers where cuts meet. It fails if it finds any. Run it on
  whatever you changed, whenever you generate.
* `just shots PROJECT OBJECT audit` draws a close-up of each spot the audit
  found, to `tmp/shots/PROJECT/`. `just shots PROJECT OBJECT [X,Y,Z]` draws
  the whole object or view, or a close-up of the point given. **Look at a
  spot's pictures before calling it fixed or deliberate.** An object lists
  the spots it leaves sharp on purpose in its `skip_audit`: see
  `crates/generator/src/audit.rs`.
* `just models generate PROJECT --want fits,printing` reports how the pieces
  of each view fit each other (gaps and overlaps), and how each piece prints
  (what touches the bed, and what overhangs).
* `just view PROJECT OBJECT` opens an object or view in FreeCAD, with its
  pieces named, colored and grouped.
* `just web` serves the models' page, and rebuilds it as the sources change.
* `just diff [COMMIT] [PROJECT...]` opens FreeCAD on what the changes since
  a commit (HEAD by default) do to each piece. It builds the command line at
  that commit to draw the old version, so the commit must already have the
  `diff` command. Where brepkit can't cut the old piece from the new one, the
  two are shown whole, side by side.

## Drawing

* Draw in 2D and extrude, rather than cutting solids from solids.
* Draw something with many cells, like a honeycomb, as one profile, and
  extrude it once.
* Where several things are cut from one solid, fuse them first and cut once.
* brepkit refuses some cuts: ones where a face of one solid lies in a face of
  the other, or where an edge only touches another edge. Make the cutting
  solid extend a little past the solid it cuts.

## OrcaSlicer

* OrcaSlicer is a sandboxed AppImage, so look things up in `$ORCA_SOURCE`,
  not in the binary. Settings are defined in
  `src/libslic3r/PrintConfig.cpp`, bundled presets are in
  `resources/profiles/Snapmaker`, and user presets are in
  `~/.config/OrcaSlicer/user`.
* `just slice gen/….3mf` slices a project to `tmp/slice/`, so you can check
  how its settings come out in the G-code.
* `solid_infill_direction` is the angle of the first layer's lines on the
  bed, counter-clockwise from +x: 0 runs along x, and 90 runs along y.

## Design

* Glue, bolts and mixed media are fine. When in doubt, ask.
* Chamfer or fillet most edges. Glued parts get crush ribs and joints.
* Only set a slicer setting when the part truly needs it, and add a comment
  saying why.

## Writing

Comments, commit messages and docs are read by someone who has not seen the
conversation or the diff. Write full sentences with a subject and a verb, and
name the thing you mean instead of "it", "its" or "what was". Older commits
and comments in this repo are terser than this, so don't use them as a model.

A commit subject is `scope: Imperative verb + what changed`:

* `orca: Prefix each plate's name with its project's name`
* `feast-for-odin: Port the open trays to Rust`
* `diff: Show only the changed region of a piece, where brepkit can cut it`

The body says why the change was needed and what it does now, in plain
sentences.

A comment says why the code is the way it is, in a sentence that still makes
sense to someone who reads only that file:

* `// Orca names the G-code after the plate, so the plate's name includes the
  project's name.`
* `/// The gap between the tray wall and the tube, in mm. It is tight because
  the tube must not rattle.`

## Reporting

When a task is done, report only the headlines: what was made, whether it
passes, and anything that must be checked or decided before printing. Keep
the report to a few lines. Leave the design's details in the code and the
README, and give them only when asked.
