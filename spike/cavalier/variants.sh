#!/usr/bin/env bash
# Runs the cases as they are, then the fuzzing with each of cavalier's and
# our options changed, to out/: what each option is for.
set -uo pipefail
cd "$(dirname "$0")"
mkdir -p out
SPIKE_FUZZ=50 ./run.sh >out/run.txt 2>&1
for v in SPIKE_EPS=1e-4 SPIKE_EPS=1e-6 SPIKE_EPS=1e-7 SPIKE_COLLAPSED=none SPIKE_TIDY=cavalier \
    SPIKE_UNPINCH=0 SPIKE_OFFSET=shape SPIKE_OFFSET=plain; do
    env "$v" SPIKE_FUZZ=25 ./run.sh fuzz >"out/fuzz-$v.txt" 2>&1
done
grep -c FAIL out/*.txt
