# The models' page

A page that draws, shows, compares and exports the projects of
`crates/generator` in a browser. The G-code scripts, and uploading to the
printer, still need `f`.

* `just serve` serves the page at <http://localhost:8790>, and rebuilds it as
  the sources change.
* `just dist` writes the page to `dist/`, for any static host.

The front page lists categories, a category lists what the designs are for,
such as a game, and that lists its designs. One that has a single design opens
it directly.

## Parts

Everything but the page's HTML and CSS, in `static/`, is Rust, in `crates/`:

* `catalog` has the categories and what is in them. **A new project needs an
  entry there**, and a test in `generator` fails until it has one.
* `page` is the page, written with [Dioxus](https://dioxuslabs.com). The
  address after `#` holds the design, what is shown and the parameters, so an
  address can be shared. `module.rs` runs the drawing module in workers. Each
  object is drawn in a worker of its own, and what one worker drew is handed
  to the next that needs it, for a view or a plate.
* `viewer` shows, moves, cuts and measures the pieces. It draws with WebGL,
  and its handles are the `transform-gizmo` crate's. Everything but its
  renderer is tested without a screen.
* `draw` is the drawing module: the generator and brepkit, as wasm. It is apart
  from the page so that a new build of it can replace it while the page stays
  as it is.
* `wire` has what the page and the drawing module say to each other. The page
  also calls modules built from older commits, so a new field in it needs a
  default.
* `serve` is the local server. It builds both modules, writes files to `gen/`,
  opens them in OrcaSlicer, and builds the drawing module as of another
  commit. It listens only on this computer, and takes orders only from its own
  page.

In a devcontainer, the server runs from when the container starts, so each
worktree can have its own. `devconcurrent up` starts the container, and serves
the page at `http://<workspace>.models.test`. The server logs to
`tmp/serve.log`. The container has no OrcaSlicer, so the page there leaves out
opening files in it, but can still download them.

Without the server, the page leaves out what needs it: opening in OrcaSlicer,
and comparing with commits. A commit from before `crates/draw` can't be
compared with here: use `just diff`.

## Keys

S, G, R and M pick the tool: select, move, turn and measure. F fits the view,
X turns the section on and off, H hides what is picked, and Escape goes back
to selecting.

## Why it is so

* **Two modules, and a server of its own.** An edit to a project shows in
  about 4 s, and nothing on the page is lost. Dioxus can patch a running page
  itself, but that saves only about 0.5 s, because most of the wait is for the
  drawing, and it needs the `dx` tool at a version that matches
  wasm-bindgen's.
* **Workers with a module each, rather than threads.** They need no shared
  memory, so the page works on hosts such as GitHub Pages that can't set the
  headers shared memory needs.
* **Both sides of a comparison are drawn in wasm.** Wasm's sines differ from
  glibc's in their last digits, which is enough for some solids to come out
  with slightly other edges than the command line draws. Comparing the two
  would show differences that aren't there.
* **A comparison gives up on a piece after 15 s.** Cutting an intricate piece
  from itself changed can take minutes, so the page then shows the old and the
  new piece whole, over each other.

## Before it is hosted

* The page should credit the work of others that the projects use, as the
  table in the repo's README does, and the fonts' license files should go
  beside the fonts.
* brepkit is AGPL, so the link to the source on the front page should name the
  commit that the page was built from.
* The 3MF files name OrcaSlicer settings for a Snapmaker U1. The printer form
  changes the bed and the tool heads, and there are STL files for other
  slicers, but no other printer has been tried.
