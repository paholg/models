"""Reads the STEP files compare.mjs --step wrote back into OCCT, and checks
each against reference.json: that brepkit's output is a solid another kernel
takes for valid, of the same volume.

    uv --project python run spike/brepkit/check_step.py
"""

import json
from pathlib import Path

from build123d import import_step

out = Path(__file__).parent / "out"
reference = json.loads((out / "reference.json").read_text())
bad = 0
for case, ref in reference.items():
    for panel, want in ref["panels"].items():
        path = out / f"{case}-{panel}.step".replace(" ", "_")
        shape = import_step(path)
        solids = shape.solids()
        diff = shape.volume - want["volume"]
        ok = shape.is_valid and len(solids) == 1 and abs(diff) < 1e-6 * want["volume"]
        bad += not ok
        if not ok or case == "default":
            print(
                f"{case:9} {panel:10} valid {shape.is_valid!s:5} solids {len(solids)}"
                f" faces {len(shape.faces())}/{want['faces']} volume diff {diff:.1e}"
            )
print(f"{bad} of {sum(len(r['panels']) for r in reference.values())} bad")
