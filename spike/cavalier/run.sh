#!/usr/bin/env bash
# Builds and runs the spike's cases, with three system fonts for the glyphs.
# Arguments go to the binary: a part of a case's name runs just those.
set -euo pipefail
cd "$(dirname "$0")"
fonts=$(for f in 'DejaVu Sans' 'DejaVu Serif' 'Monaspace Neon'; do fc-match -f '%{file}\n' "$f"; done | paste -sd:)
cargo build --release --quiet
SPIKE_FONTS="${SPIKE_FONTS:-$fonts}" exec ./target/release/cavalier-spike "$@"
