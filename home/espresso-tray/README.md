# Espresso tray

A block with a pocket for each tool, two rows of three: `espresso-tray`.
310.1 x 209.0 x 12 mm as it is. Printed for now, as two halves glued at a
dovetailed seam, since it's wider than the bed; to be made of wood in time,
in one piece, from `gen/espresso-tray/assembly.step`.

| Where        | Tool              | Tool's size                 | Depth |
| ------------ | ----------------- | --------------------------- | ----- |
| Front left   | Scale's plate     | 101 x 101, corners about 12 | 2.5   |
| Front middle | Portafilter stand | 94.4 across, its wall 10.4  | 10    |
| Front right  | Dosing ring       | 75.3 across                 | 5     |
| Back left    | Dosing tray       | 44 across its foot          | 6     |
| Back middle  | WDT stand         | 51.5 across                 | 7.5   |
| Back right   | Tamper            | 58.4 across                 | 5     |

Each pocket is its tool's size and 0.75 mm more a side; but 0.2 mm for the
portafilter stand and the WDT stand, which stay in but for cleaning.

* The portafilter stand is a tube, and its pocket a groove for its wall:
  the tray holds it inside and out.

* The scale is an Acaia Lunar: 105 x 105 x 15 mm by Acaia's product sheet.
  Its bottom 2 mm is a plate about 101 mm wide, by that sheet's drawing,
  and the pocket holds the plate alone: the scale stands over its rim. The
  scale's corners are no one arc, but about 14 mm in radius; the plate's
  are taken as 2 mm less. The plate's size and corners are off a drawing:
  to be checked against the scale, `scale.size` and `scale.corner`.
* The dosing tray is Loveramics', the large one. Its foot was measured.
  By a photo of its side against a rule, it's about 9.5 mm wider a side
  6 mm up from its foot. The seat is a flat for the foot and a cove of
  12 mm radius from it up to the top, 11 mm wider a side there: to be
  checked against the tray, `dosing_tray.depth` and `dosing_tray.cove`.
  It sits sideways, its spout to one side, and is about 77 mm wide front
  to back over its seat, `dosing_tray.body`: its cell is that deep, which
  leaves 6.75 mm between it and the scale.
