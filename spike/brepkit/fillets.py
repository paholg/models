"""The fillets features.mjs tries, as build123d makes them: out/fillets.json.

uv --project python run spike/brepkit/fillets.py
"""

import json
from pathlib import Path

from build123d import Box, Pos, chamfer, fillet

BLOCK, FLOOR, WALL = (60, 40, 20), 2, 5


def tray():
    block = Pos(BLOCK[0] / 2, BLOCK[1] / 2, BLOCK[2] / 2) * Box(*BLOCK)
    pocket = Pos(BLOCK[0] / 2, BLOCK[1] / 2, FLOOR + BLOCK[2] / 2) * Box(
        BLOCK[0] - 2 * WALL, BLOCK[1] - 2 * WALL, BLOCK[2]
    )
    return block - pocket


def near(a, b):
    return abs(a - b) < 1e-6


def in_pocket(p):
    return 1 < p.X < BLOCK[0] - 1 and 1 < p.Y < BLOCK[1] - 1


def ends(e):
    return e.position_at(0), e.position_at(1)


def vertical(a, b):
    return near(a.X, b.X) and near(a.Y, b.Y) and not near(a.Z, b.Z)


def edges(solid, where):
    return [e for e in solid.edges() if where(*ends(e))]


PICKS = {
    "pocket corners": lambda a, b: vertical(a, b) and in_pocket(a),
    "outside corners": lambda a, b: vertical(a, b) and not in_pocket(a),
    "top rim": lambda a, b: near(a.Z, BLOCK[2]) and near(b.Z, BLOCK[2]),
    "pocket floor": lambda a, b: (
        near(a.Z, FLOOR) and near(b.Z, FLOOR) and in_pocket(a) and in_pocket(b)
    ),
    "foot": lambda a, b: near(a.Z, 0) and near(b.Z, 0),
}
CHAINS = {
    "fillet: pocket corners 3": [("fillet", "pocket corners", 3)],
    "fillet: outside corners 3": [("fillet", "outside corners", 3)],
    "fillet: top rim 1, corners sharp": [("fillet", "top rim", 1)],
    "fillet: pocket floor 2, corners sharp": [("fillet", "pocket floor", 2)],
    "fillet: all corners 3, then top rim 1": [
        ("fillet", "pocket corners", 3),
        ("fillet", "outside corners", 3),
        ("fillet", "top rim", 1),
    ],
    "fillet: pocket corners 3, then floor 2": [
        ("fillet", "pocket corners", 3),
        ("fillet", "pocket floor", 2),
    ],
    "tray: corners 3, foot chamfer 0.6, rim 1, floor 2": [
        ("fillet", "pocket corners", 3),
        ("fillet", "outside corners", 3),
        ("chamfer", "foot", 0.6),
        ("fillet", "top rim", 1),
        ("fillet", "pocket floor", 2),
    ],
}

out = {}
for name, chain in CHAINS.items():
    solid, counts = tray(), []
    try:
        for what, which, by in chain:
            picked = edges(solid, PICKS[which])
            counts.append(len(picked))
            solid = (chamfer if what == "chamfer" else fillet)(picked, by)
        out[name] = {
            "volume": solid.volume,
            "valid": solid.is_valid,
            "faces": len(solid.faces()),
            "edges": counts,
        }
    except Exception as e:  # noqa: BLE001
        out[name] = {"error": f"{type(e).__name__}: {e}", "edges": counts}
    print(name, out[name])

path = Path(__file__).parent / "out" / "fillets.json"
path.write_text(json.dumps(out, indent=1))
