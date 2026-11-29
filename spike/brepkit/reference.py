"""The card box's panels as build123d draws them, measured, for the brepkit
port to be checked against: out/reference.json.

    uv --project python run spike/brepkit/reference.py [CASES.json]

With a file of cases (see sweep.mjs), theirs instead, to out/reference-CASES.json.
"""

import json
import sys
import time
from pathlib import Path
from typing import Any

from designs.card_box import CardBox

# The boxes the port is compared at: the default, and a few a user might ask
# for. A file's cases are JSON, so a case is whatever it holds.
CASES: dict[str, dict[str, Any]] = {
    "default": {},
    "small": {"sleeve": (59.0, 92.0), "stack": 30.0},
    "thick": {"stack": 75.0, "wall_thickness": 2.4},
    "low seam": {"seam_drop": 40.0, "lid_back_height": 20.0},
}


def measure(shape) -> dict:
    box = shape.bounding_box()
    return {
        "volume": shape.volume,
        "area": shape.area,
        "bbox": [*box.min, *box.max],
        "faces": len(shape.faces()),
        "edges": len(shape.edges()),
        "solids": len(shape.solids()),
        "valid": shape.is_valid,
    }


out_dir = Path(__file__).parent / "out"
path = out_dir / "reference.json"
if len(sys.argv) > 1:
    given = Path(sys.argv[1])
    CASES = json.loads(given.read_text())
    path = out_dir / f"reference-{given.name}"

out = {}
for name, args in CASES.items():
    start = time.perf_counter()
    try:
        shells = CardBox(**args)._shells
    except Exception as e:  # noqa: BLE001
        out[name] = {"args": args, "error": f"{type(e).__name__}: {e}"}
        continue
    seconds = time.perf_counter() - start
    out[name] = {
        "args": args,
        "seconds": seconds,
        "panels": {panel: measure(shape) for panel, shape in shells.items()},
    }

out_dir.mkdir(exist_ok=True)
path.write_text(json.dumps(out, indent=1))
