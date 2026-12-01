3D models for a Snapmaker U1 (Extended firmware, 10.0.0.15), drawn in Rust
with brepkit and sliced in OrcaSlicer.

## Layout

* `crates/generator`: the projects, and all that draws, lays out and audits
  them. It knows no kernel and no printer: `Kernel` and `Printer` are handed
  to it. To run in a browser, in time.
  * `src/projects/`: projects, one per print, each in `PROJECTS` in `lib.rs`.
  * `src/designs/`: designs shared between projects.
* `crates/kernel-brepkit`: brepkit as a `Kernel`. The only AGPL dependency.
* `crates/cli`: `models`, the command line, with the printer here. Its tests
  hold each project to what build123d made of it.
* `<scope>/<thing>/`: what a project includes (SVGs, JSON), its README, and
  the Python it was first drawn in.
* `python/`: the build123d those ran on, `slice.py`, `spools.py`, and the
  G-code scripts' library.
* `gcode/`: scripts that write G-code to `tmp/`.
* `f` (`nix/f.sh`): TUI to generate, preview and upload. Never starts prints.
* `TODO.md`: next steps per project.
* Scratch output goes in `tmp/`.

## Projects

A project is a type that is `Typed` (`crates/generator/src/project.rs`): a
name, a description, parameters of a type of its own, and a `design` that
turns those into a `Design` without drawing anything. Parameters are checked
there, and one that can't be is an `Invalid` naming it. A design is the
objects to print and views to only look at, each a closure that draws it and
a description. What can't be set from here, like a filament's cooling, goes
in an object's or the design's `tuning`, which `f` shows over its keys. An
object is one or more `Piece`s, each with its own name, color and slicer
settings, which become its parts in Orca.

Each piece has its own color, and two positions from where it's drawn: `at`,
where it sits when assembled, and `place`, where it's printed. Both are moves
and turns, never mirrors: a mirrored part is a piece of its own. A `View`
draws nothing of an object's: it takes the pieces of the objects it `uses`,
where they sit, and arranges them, adding whatever isn't printed, like bought
hardware. A project's views are its assemblies; one with several objects
lists `plates` to lay them out for printing.

Give pieces a `parent`, to group them in a CAD program.

Each object is drawn on a thread and in a kernel of its own, with the design
asked for again there: keep `design` fast, and make every solid an object
uses with the `Draw` it's given.

`just generate PROJECT` writes the project's Orca projects to `gen/PROJECT/`,
and a STEP file of each object and view. **Run it after each set of changes
to a project.** `just generate PROJECT NAME...` writes just the objects and
views named, and leaves the rest, the plates too, as it was: a view named
takes the objects it uses. `just models list` has the projects' names, and
`just models design PROJECT` what one makes; every command takes
`--output json`, and `--help`.

`just audit PROJECT [OBJECT]` lists an object's spots: edges left sharp, and
slivers where cuts meet; it fails if there are any. Run it with generating,
on what you changed. And `just shots PROJECT OBJECT audit` draws each close
up, to `tmp/shots/PROJECT/`, as `just shots PROJECT OBJECT [X,Y,Z]` does the
whole object or view, or any spot. **Look at a spot's pictures before calling
it fixed, or deliberate.** What an object leaves sharp on purpose, it lists as
its `skip_audit`: see `crates/generator/src/audit.rs`.
`just models generate PROJECT --want fits,printing` lists how a view's pieces
fit each other, gaps and overlaps, and how each piece prints: what's on the
bed, and what overhangs.

`just view PROJECT OBJECT` opens an object or view in FreeCAD, its pieces
named, colored and grouped, and `just diff [COMMIT] [PROJECT...]` shows there
what the changes since a commit (HEAD by default) do to each piece. It builds
that commit's command line to draw what was, so the commit must be one that
has `diff`. Pieces brepkit can't cut from each other are shown whole, old
beside new.

## Drawing

* Draw in 2D and extrude, rather than cutting solids from solids.
* Draw something with many cells, like a honeycomb, as one profile extruded
  once.
* Where several things are cut from one solid, fuse them and cut once.
* brepkit refuses some cuts: faces that lie in each other, an edge that just
  touches another. Draw what's cut a little past what it's cut from.
* A project's test in `crates/cli/tests/` holds its volumes and bounds:
  update what it expects only for a change that's meant.

## OrcaSlicer

* It's a sandboxed AppImage: look in `$ORCA_SOURCE`, not the binary.
  Settings are in `src/libslic3r/PrintConfig.cpp`, bundled presets in
  `resources/profiles/Snapmaker`; user presets in `~/.config/OrcaSlicer/user`.
* `just slice gen/….3mf` slices to `tmp/slice/` to check settings in G-code.
* `solid_infill_direction` is the angle of the first layer's lines on the
  bed, counter-clockwise from +x: 0 runs along x, 90 along y.

## Design

* Glue, bolts and mixed media are fine; when in doubt, ask.
* Chamfer or fillet most edges. Glued parts get crush ribs and joints.
* Only set slicer settings a part truly needs, with a comment saying why.
