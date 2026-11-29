#!/usr/bin/env bash
# Runs every case at each grid size on brepkit and on build123d:
# out/bench.jsonl, a line a run. A kernel that
# takes more than LIMIT seconds for a case isn't asked for it any larger.
#
#     spike/brepkit-rs/bench.sh [SIZES...]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
sizes=("${@:-5 10 20 30}")
[ $# -eq 0 ] && sizes=(5 10 20 30)
cases=(hex-face cyl-seq cyl-batch hex-seq hex-batch pocket-seq pocket-batch tray-fillet lattice-seq lattice-batch)
LIMIT=${LIMIT:-120}
mkdir -p "$here/out"
(cd "$here" && cargo build --release --bin bench -q)

run() { # kernel
  local out="$here/out/bench-$1.jsonl"
  : > "$out"
  for c in "${cases[@]}"; do
    for n in "${sizes[@]}"; do
      local line
      case $1 in
        brepkit) line=$(timeout "$LIMIT" "$here/target/release/bench" "$c" "$n" 2>/dev/null) ;;
        build123d) line=$(cd "$root" && timeout "$LIMIT" uv --project python run spike/brepkit-rs/bench.py "$c" "$n" 2>/dev/null) ;;
      esac || true
      if [ -z "$line" ]; then
        echo "{\"kernel\": \"$1\", \"case\": \"$c\", \"n\": $n, \"timeout\": $LIMIT}" >> "$out"
        break
      fi
      echo "$line" >> "$out"
    done
  done
}
# Side by side: each is one thread, on its own core.
run brepkit & run build123d & wait
cat "$here"/out/bench-{brepkit,build123d}.jsonl > "$here/out/bench.jsonl"
echo "done: $(wc -l < "$here/out/bench.jsonl") runs"
