# Sendspin audio case

A snap-together case for a [SendspinZero](https://github.com/RealDeco/SendspinZero)
audio player with left, right and S/PDIF RCA jacks. The `names`
parameter makes a base and a lid for each name:

```
just models generate sendspin-audio --want orca --set 'names=["din", "kitchen"]'
```

Put `\n` in a name to break it over two lines: `"paho\noffice"`.

## Parts

* ESP32-S3 SuperMini
* PCM5102A DAC board, 17 x 32.3 mm
* 3 panel-mount RCA jacks with a 7.7 mm thread
* 390 ohm resistor

## Wiring

The boards are shown from above, as they sit in the case. Dashed lines are
ground.

![The wires between the ESP32, the DAC and the three RCA jacks](wiring.svg)

The DAC is silent without these solder bridges. Some boards come with the
front one already joined.

![The solder bridges on the back and the front of the DAC](bridges.svg)

## Assembly

1. Put the RCA jacks in their holes, with the nuts inside. If a nylon washer
   has a shoulder, face the shoulder away from the wall or leave the washer
   off.
2. Press in the ESP32, USB end first, and the DAC, wired end first under the
   two catches. Push the other end of each board down until its two clips
   snap over it. To take a board out, bend its clips back.
3. Snap the lid on.

To open the case, pry the lid up at the notch in the USB end.

## Firmware

S/PDIF is on pin 7, because the DAC uses SendspinZero's usual S/PDIF pin (4).
Set `i2s_dout_pin: GPIO7` and `spdif_mode: true` in the ESPHome config.
Running the DAC and S/PDIF from one firmware is untested.
