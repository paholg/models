"""build123d's numbers for what the spike can't work out by hand: the Set
box's squiggle, solid and outlined, as games/set/box.py draws it. And
GEOS's, by way of shapely, for the squiggle's offsets: build123d's own are
of OCCT's approximations of the offsets of the curves, and are 0.05% out.

    uv --project python run spike/cavalier/reference.py

Its output is copied into src/main.rs, as `reference`.
"""

from pathlib import Path

from build123d import Kind, Sketch, import_svg, offset, scale
from shapely import Polygon

from build.cad import sketch

root = Path(__file__).resolve().parents[2]

# As games/set/box.py has them.
card_w = 17
squiggle_size = (0.634, 0.323)
symbol_line = 0.8

shape = sketch(Sketch() + import_svg(root / "games/set/squiggle.svg"))
box = shape.bounding_box()
sx = card_w * squiggle_size[0] / box.size.X
sy = card_w * squiggle_size[1] / box.size.Y
line = symbol_line * 2 / (sx + sy)

inner = offset(shape, -line, kind=Kind.ARC)
outlined = sketch(shape - inner)

print(f"import_min = ({box.min.X!r}, {box.min.Y!r})")
print(f"import_size = ({box.size.X!r}, {box.size.Y!r})")
print(f"import_area = {shape.area!r}")
print(f"import_edges = {len(shape.edges())}")
print(f"line = {line!r}")
print(f"inner_area = {inner.area!r}")
print(f"inner_edges = {len(inner.edges())}")
print(f"outlined_area = {outlined.area!r}")
print(f"scaled_area = {scale(shape, (sx, sy, 1)).area!r}")
print(f"scaled_outlined_area = {scale(outlined, (sx, sy, 1)).area!r}")
for d in (-0.5 * line, 0.5 * line, line):
    print(
        f"offset {d / line:+.1f} line: area = {offset(shape, d, kind=Kind.ARC).area!r}"
    )

# The outline as 400 points an edge, its rounds 256 to a quarter turn.
wire = shape.faces()[0].outer_wire()
points = [e.position_at(i / 400) for e in wire.order_edges() for i in range(400)]
polygon = Polygon([(p.X, p.Y) for p in points])
print(f"polygon_area = {polygon.area!r}")
for d in (-line, -0.5 * line, 0.5 * line, line):
    area = polygon.buffer(d, quad_segs=256).area
    print(f"polygon offset {d / line:+.1f} line: area = {area!r}")
