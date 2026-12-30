# Lint, check the formatting of, and type-check the repo's Python: python/,
# gcode/ and what lays a project's parts out. And lint, check the formatting of, and test its Rust:
# crates/.
check:
    ruff check
    ruff format --check
    # By way of uv, to make the environment ty.toml points at.
    uv --project python run ty check
    tombi lint --error-on-warnings
    cargo fmt --check
    cargo clippy --all-targets -- --deny warnings
    cargo test

up:
    nix flake update
    uv --project python lock --upgrade

python *args:
    uv --project python run {{args}}

# Run a design script, then open the G-code and HTML preview it writes.
preview file:
    #!/usr/bin/env bash
    set -euo pipefail
    out=$(uv --project python run {{file}})
    echo "$out"
    while read -r f; do
        case "$f" in
            *.gcode) setsid prusa-gcodeviewer "$f" >/dev/null 2>&1 & ;;
            *.html) xdg-open "$f" >/dev/null 2>&1 & ;;
        esac
    done <<< "$out"

# The projects' command line, crates/cli: `just models --help`.
[positional-arguments]
models *args:
    @cargo run --quiet --release --package cli -- "$@"

# Write a project's Orca projects to gen/<project>/, one of each object and one of its plates,
# and a STEP file of each object and view. Or, with the names of objects and views, just theirs,
# leaving the rest as it is: a view named takes the objects it uses.
generate project *names:
    cargo run --quiet --release --package cli -- generate "{{project}}" {{names}} --want step,orca

# Write an object or view of a project to gen/<project>/<object>.step and open it in FreeCAD.
view project object:
    cargo run --quiet --release --package cli -- generate "{{project}}" "{{object}}"
    setsid freecad "gen/{{project}}/{{object}}.step" nix/fit.FCMacro >/dev/null 2>&1 &

# Look a project's objects, or those named, over for edges left sharp and for slivers where
# cuts meet (see crates/generator/src/audit.rs).
audit project *objects:
    cargo run --quiet --release --package cli -- generate "{{project}}" {{objects}} --want audit

# Write pictures of an object or view of a project to tmp/shots/<project>/<object>-*.png: from
# all round, or close up at each X,Y,Z given, or, with `audit`, at each spot its audit finds.
[positional-arguments]
shots project object *where:
    #!/usr/bin/env bash
    set -euo pipefail
    looks=()
    for where in "${@:3}"; do looks+=(--look="$where"); done
    cargo run --quiet --release --package cli -- generate "$1" "$2" --want shots --out tmp/shots "${looks[@]}"

# Open FreeCAD on what the working tree's changes since a commit (HEAD by default) do to each
# piece of each project, or of the projects named: green for what they add, red for what they
# remove, gray for what stays (see crates/generator/src/diff.rs).
diff against="HEAD" *projects:
    cargo run --quiet --release --package cli -- diff --against "{{against}}" {{projects}}
    [ ! -e tmp/diff/diff.step ] || setsid freecad tmp/diff/diff.step nix/fit.FCMacro >/dev/null 2>&1 &

# Serve the page in web/ at http://localhost:8790, to pick, set up, draw, look over and open the
# projects in a browser. It rebuilds as the sources change.
web *args:
    cargo run --quiet --release --package serve -- {{args}}

# The same, and with SolidCraft's web app to open models in: a download of 130 MB.
web-solidcraft *args:
    SOLIDCRAFT_WEB=$(nix build .#solidcraft-web --no-link --print-out-paths) just web {{args}}

# Write the page to dist/web, as files for any static host to serve.
web-dist:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build --release --package web --target wasm32-unknown-unknown
    out=dist/web
    rm -rf "$out"
    mkdir -p "$out"/{wasm,three,fonts}
    cp web/*.{html,css,js} "$out"
    wasm-bindgen --target web --no-typescript --out-dir "$out/wasm" \
        target/wasm32-unknown-unknown/release/web.wasm
    # Only the features that Rust's wasm uses already: with all of them, wasm-opt writes a module
    # that browsers refuse.
    wasm-opt -O2 --strip-debug --strip-producers --enable-bulk-memory \
        --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals \
        --enable-reference-types --enable-multivalue \
        "$out/wasm/web_bg.wasm" -o "$out/wasm/web_bg.wasm"
    # crates/serve serves the same layout.
    cp "$THREE_JS"/build/three.{module,core}.js "$THREE_JS/LICENSE" "$out/three"
    cp "$THREE_JS"/examples/jsm/controls/{Orbit,Transform}Controls.js "$out/three"
    cp "$WEB_FONTS"/* "$out/fonts"
    (cd "$out/fonts" && jq --null-input '$ARGS.positional' --args -- *) > "$out/fonts.json"
    mv "$out/fonts.json" "$out/fonts/index.json"
    chmod -R u+w "$out"
    du -sh "$out"

# Slice one of those projects with Orca's CLI, to tmp/slice/<project>.gcode, for checking what a
# print comes out as. Takes --machine, --process and --filament preset names (see python/slice.py).
[positional-arguments]
slice project *args:
    @uv --project python run python/slice.py "$@"

# Check that the printer's loaded filaments and Spoolman agree, so Orca's filament sync picks the
# right presets (see python/spools.py).
spools:
    @uv --project python run python/spools.py
