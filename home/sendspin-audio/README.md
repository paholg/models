# Sendspin audio case

A snap-together case for a Sendspin audio player: `sendspin-audio`. It is
50.6 x 55.8 x 18.7 mm as it is, and holds a Waveshare ESP32-S3-Zero and a
PCM5102A DAC board side by side. The ESP32's USB-C port is in one end wall,
its end level with the outside of the wall, and the left and right
panel-mount RCA jacks are in the other. The S/PDIF RCA jack is by itself
in the side wall beside the ESP32, behind that board. The DAC's 3.5 mm jack
stays on its board, unused, inside the case.

The name on the lid is the `name` parameter. It is inlaid flush in the lid's
top in `name_color`, and is made smaller if it is too long for the lid.

The case is larger than its parts need. The boards are joined by loose
wires soldered to their tops, and the room is for those wires and for
fitting the jacks: `WORK`, `NUT_SIDE` and `rca_pitch` set how much.

## How it goes together

* Each board lies component side up on four posts under its corners,
  between fences. A pocket is 0.2 mm longer and wider than its board, and
  four thin crush ribs on its fences push the board to one side and one
  end of it, so that the board goes in with a light push and does not
  rattle. Nothing in the base holds a board down but its near end, so the
  boards lift out when the lid is off.
* The ESP32 goes in USB end first, so that its receptacle sits in its hole
  in the wall. The DAC lies with the end its wires are soldered to at the
  USB wall, under two small catches on that wall, and its 3.5 mm jack
  toward the case's wall.
* The RCA jacks go through the holes in the walls, with a washer and the
  nut inside. The holes fit the jacks' 7.7 mm thread. The outer nylon
  washer's 9.6 mm shoulder is made to keep a jack off a metal panel, and is
  not needed here, so that washer goes on shoulder out, or is left off.
* The lid presses on. A ridge on each side of its lip snaps into a groove in
  the base's side walls, and a finger under the lid comes down on the far
  end of each board and holds it. Keep the wires clear of the two fingers
  as the lid goes on.
* To open the case, put a blade or a fingernail in the notch at the top of
  the USB wall and lift the lid.

## Measures

The boards and the RCA jacks were measured with calipers.

* The ESP32-S3-Zero's board is 18 x 23.4 x 1 mm, and 25 mm long with its
  USB-C receptacle. Where the receptacle and the antenna are on the board
  is from Waveshare's drawing and 3D model. The antenna is on the far end,
  which is why the finger there is off to one side.
* The DAC's board is 17 x 32.3 x 1.65 mm. Its 3.5 mm jack is 9 x 6 mm,
  2.8 mm from the far end, sticks out 1.55 mm past the long edge, and makes
  the board 6.3 mm high.
* An RCA jack has a 7.7 mm thread, a 12 mm hexagonal nut 2 mm thick, and
  14.9 mm nylon washers. It is 17.5 mm from the start of its thread to the
  end of its solder tab, so it reaches 14.9 mm into the case past a 1 mm
  washer and the wall.

The posts hold only the outermost 1 mm of each board's corners (`GRIP`),
because both boards have pads close to their corners.

The case's height comes from the RCA jacks' washers, its width from the
S/PDIF jack's reach beside the left jack, and its length from the DAC and
the reach of the jacks behind it.
