#!/usr/bin/env bash
# Slice each project the spike writes with Orca's CLI, by way of `just slice`,
# and say what came out of each: whether it sliced, where its objects are,
# its layers, the tools it uses, its pauses, and the settings it ran with.
#
# Usage: verify.sh [NAME...], from anywhere; with no names, every project in out/.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
cd "$root"

(cd "$here" && cargo run -q >/dev/null 2>&1) || exit 1

names=("$@")
if [ ${#names[@]} -eq 0 ]; then
    for f in "$here"/out/*.3mf; do names+=("$(basename "$f" .3mf)"); done
fi

for name in "${names[@]}"; do
    echo "== $name"
    rm -f tmp/slice/"$name".gcode tmp/slice/"$name"-plate_*.gcode
    if ! said=$(just slice "$here/out/$name.3mf" 2>&1); then
        echo "  FAILED: $(echo "$said" | grep -v '^\(machine\|process\|filament\):\|^  \|^error: recipe\|^$' | head -4)"
        continue
    fi
    echo "$said" | grep '^  ' | sed 's/^/  applied:/'
    for g in tmp/slice/"$name".gcode tmp/slice/"$name"-plate_*.gcode; do
        [ -e "$g" ] || continue
        echo "  $(basename "$g")"
        # Each object's name, the middle of its outline, how far that is from
        # the plate's first object's, and the outline's size. The CLI moves a
        # plate's objects together to the middle of the bed (see as_cli_reads
        # in python/slice.py), so only the last two say where things are.
        grep '^EXCLUDE_OBJECT_DEFINE' "$g" | awk '{
            name = $2; center = $3; sub(/^CENTER=/, "", center); split(center, c, ",")
            poly = $0; sub(/.*POLYGON=/, "", poly); gsub(/[][]/, " ", poly); n = split(poly, p, /[ ,]+/)
            x0 = y0 = 1e9; x1 = y1 = -1e9; k = 0
            for (i = 1; i <= n; i++) if (p[i] != "") {
                k++; v = p[i] + 0
                if (k % 2) { if (v < x0) x0 = v; if (v > x1) x1 = v }
                else { if (v < y0) y0 = v; if (v > y1) y1 = v }
            }
            if (NR == 1) { fx = c[1]; fy = c[2] }
            printf "    object %s at %s, %+.2f %+.2f from the first, %.2f x %.2f\n", name, center, c[1] - fx, c[2] - fy, x1 - x0, y1 - y0
        }'
        echo "    layers: $(grep -c '^;Z:' "$g"), first at $(grep -m3 '^;Z:' "$g" | cut -c4- | tr '\n' ' ')top $(grep '^;Z:' "$g" | tail -1 | cut -c4-)"
        echo "    tools: $(grep -oE '^T[0-9]+' "$g" | sort -u | tr '\n' ' ')"
        echo "    types: $(grep '^;TYPE:' "$g" | sort | uniq -c | awk '{c=$1; $1=""; printf "%s=%d,", substr($0,2), c}')"
        pauses=$(grep -n -B30 -E '^(M600|M601|PAUSE)' "$g" | grep -E '^[0-9]+-;Z:' | tail -n +1 | sed -E 's/.*;Z://' | tr '\n' ' ')
        echo "    pauses: $(grep -cE '^(M600|M601|PAUSE)' "$g") $(grep -m1 -oE '^(M600|M601|PAUSE)' "$g") before layers at ${pauses:-none}"
        for key in layer_height initial_layer_print_height initial_layer_infill_speed skirt_loops; do
            echo "    $(grep -m1 "^; $key = " "$g" | cut -c3-)"
        done
    done
done
