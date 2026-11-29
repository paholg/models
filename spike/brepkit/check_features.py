"""Reads features.mjs's STEP files into OCCT: is each a valid solid there, of
the volume brepkit gave it?

    uv --project python run spike/brepkit/check_features.py
"""

from pathlib import Path

from build123d import import_step

bad = 0
files = sorted((Path(__file__).parent / "out" / "features").glob("*.step"))
for path in files:
    try:
        shape = import_step(path)
        ok = shape.is_valid and len(shape.solids()) >= 1
        said = f"valid {shape.is_valid!s:5} solids {len(shape.solids())} volume {shape.volume:.3f}"
    except Exception as e:  # noqa: BLE001
        ok, said = False, f"{type(e).__name__}: {e}"
    bad += not ok
    print(f"{'ok  ' if ok else 'FAIL'} {path.stem[:58]:58} {said}")
print(f"{bad} of {len(files)} bad")
