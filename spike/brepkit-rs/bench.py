"""One boolean-heavy part, timed: what src/bin/bench.rs draws, in build123d.

    uv --project python run spike/brepkit-rs/bench.py CASE N [raw]

As this repo's projects draw, with build123d's operators; or, with `raw`, with
the methods under them, which at 3 by 3 take as long and leave as many faces.
"""

import json
import sys
import time
from math import cos, pi, sin, sqrt

from build123d import (
    Box,
    Cylinder,
    Face,
    Part,
    Pos,
    Wire,
    extrude,
    fillet,
)

PITCH, THICK = 10.0, 3.0
HOLE, HEX, POCKET, FLOOR, BAR = 3.0, 4.0, 8.0, 1.0, 2.0


def block(lo, hi):
    size = [h - low for low, h in zip(lo, hi)]
    center = [(low + h) / 2 for low, h in zip(lo, hi)]
    return Pos(*center) * Box(*size)


def centers(n):
    return [((i + 0.5) * PITCH, (j + 0.5) * PITCH) for i in range(n) for j in range(n)]


def hexagon(x, y, z):
    return [(x + HEX * cos(k * pi / 3), y + HEX * sin(k * pi / 3), z) for k in range(6)]


def near(a, b):
    return abs(a - b) < 1e-6


def draw(case, n, raw):
    side, cells = n * PITCH, n * n
    what, how = case.split("-")

    def plate():
        return block((0, 0, 0), (side, side, THICK))

    def tools():
        out = []
        for x, y in centers(n):
            if what == "cyl":
                out.append(Pos(x, y, THICK / 2) * Cylinder(HOLE, THICK + 2))
            elif what == "hex":
                face = Face(Wire.make_polygon(hexagon(x, y, -1), close=True))
                out.append(extrude(face, THICK + 2, (0, 0, 1)))
            else:
                h = POCKET / 2
                out.append(block((x - h, y - h, FLOOR), (x + h, y + h, THICK + 1)))
        each = {
            "cyl": pi * HOLE**2 * THICK,
            "hex": 1.5 * sqrt(3) * HEX**2 * THICK,
        }.get(what, POCKET**2 * (THICK - FLOOR))
        return out, each

    def cut(a, b):
        """b a solid, or a list of them."""
        if not raw:
            return a - b
        return a.cut(*b) if isinstance(b, list) else a.cut(b)

    def fuse(a, b):
        if not raw:
            return a + b
        return a.fuse(*b) if isinstance(b, list) else a.fuse(b)

    if what in ("cyl", "hex", "pocket") and how == "seq":
        ts, each = tools()
        solid = plate()
        for t in ts:
            solid = cut(solid, t)
        return solid, side * side * THICK - cells * each
    if what in ("cyl", "hex", "pocket") and how == "batch":
        ts, each = tools()
        return cut(plate(), ts), side * side * THICK - cells * each
    if case == "hex-face":
        outline = Wire.make_polygon(
            [(0, 0, 0), (side, 0, 0), (side, side, 0), (0, side, 0)], close=True
        )
        holes = [Wire.make_polygon(hexagon(x, y, 0), close=True) for x, y in centers(n)]
        each = 1.5 * sqrt(3) * HEX**2 * THICK
        solid = extrude(Face(outline, holes), THICK, (0, 0, 1))
        return solid, side * side * THICK - cells * each
    if case == "tray-fillet":
        ts, _ = tools()
        solid = cut(plate(), ts)

        def inside(p):
            return 0.5 < p.X < side - 0.5 and 0.5 < p.Y < side - 0.5

        corners = []
        for e in solid.edges():
            a, b = e.position_at(0), e.position_at(1)
            if near(a.X, b.X) and near(a.Y, b.Y) and not near(a.Z, b.Z) and inside(a):
                corners.append(e)
        solid = fillet(corners, 2.0)
        floors = []
        for e in solid.edges():
            a, b = e.position_at(0), e.position_at(1)
            if near(a.Z, FLOOR) and near(b.Z, FLOOR):
                floors.append(e)
        print(f"  {len(corners)} corners, {len(floors)} floor edges", file=sys.stderr)
        return fillet(floors, 0.5), None
    if what == "lattice":
        bars = []
        for k in range(n):
            c = (k + 0.5) * PITCH
            lo, hi = c - BAR / 2, c + BAR / 2
            bars.append(block((0, lo, 0), (side, hi, THICK)))
            bars.append(block((lo, 0, 0), (hi, side, THICK)))
        if how == "seq":
            solid = bars[0]
            for b in bars[1:]:
                solid = fuse(solid, b)
        else:
            solid = fuse(bars[0], bars[1:]) if raw else Part() + bars
        return solid, 2 * n * side * BAR * THICK - cells * BAR * BAR * THICK
    raise SystemExit(f"no case {case}")


case, n = sys.argv[1], int(sys.argv[2])
raw = sys.argv[3:] == ["raw"]
out = {"kernel": "occt raw" if raw else "build123d", "case": case, "n": n}
start = time.perf_counter()
try:
    solid, expect = draw(case, n, raw)
    out["seconds"] = round(time.perf_counter() - start, 4)
    out |= {
        "volume": solid.volume,
        "expect": expect,
        "valid": solid.is_valid,
        "faces": len(solid.faces()),
        "solids": len(solid.solids()),
    }
except Exception as e:  # noqa: BLE001
    out["seconds"] = round(time.perf_counter() - start, 4)
    out["error"] = f"{type(e).__name__}: {e}"[:200]
print(json.dumps(out))
