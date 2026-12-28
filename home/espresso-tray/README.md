# Espresso tray

A block with a pocket for each tool, two rows of three: `espresso-tray`.
318.1 x 215.0 x 12 mm as it is. Printed for now, as two halves glued at a
dovetailed seam, since it's wider than the bed; to be made of wood in time,
in one piece, from `gen/espresso-tray/assembly.step`.

| Where        | Tool              | Tool's size                 | Depth |
| ------------ | ----------------- | --------------------------- | ----- |
| Front left   | Scale's plate     | 101 x 101, corners about 12 | 1     |
| Front middle | Dosing ring       | 75.3 across                 | 5     |
| Front right  | Portafilter stand | 94.4 across, its wall 10.4  | 10    |
| Back left    | Dosing tray       | About 44.5 across, 2 mm up  | 2     |
| Back middle  | WDT stand         | 51.5 across                 | 7.5   |
| Back right   | Tamper            | 58.4 across                 | 5     |

Each pocket is its tool's size and 0.75 mm more a side; but 0.2 mm for the
portafilter stand and the WDT stand, which stay in but for cleaning.

There is at least 10 mm between any two tools and between any two pockets,
`gap`. The spacing counts the parts of the scale and the dosing tray that
stand out past their pockets, `scale.body` and `dosing_tray.body`.

* The portafilter stand is a tube, and its pocket a groove for its wall:
  the tray holds it inside and out.

* The scale is an Acaia Lunar: 105 x 105 x 15 mm by Acaia's product sheet.
  Its bottom 2 mm is a plate about 101 mm wide, by that sheet's drawing,
  and the pocket holds the plate alone: the scale stands over its rim. The
  scale's corners are no one arc, but about 14 mm in radius; the plate's
  are taken as 2 mm less. The plate's size and corners are off a drawing:
  to be checked against the scale, `scale.size` and `scale.corner`.
* The dosing tray is Loveramics', the small one. By photos against a rule,
  its foot is about 42 mm across and 1.2 mm tall, and its side leans out
  from there, to about 44.5 mm across at 2 mm up. The pocket is shallow, so
  that it holds the foot and the side clears its rim. The fit is to be
  checked against the dosing tray, `dosing_tray.diameter` and
  `dosing_tray.depth`.
  It sits sideways, its spout to one side, and is about 77 mm wide front
  to back over its seat, `dosing_tray.body`: its cell is that deep, which
  keeps it 10 mm from the scale.
