# Sendspin audio case

A snap-together case for a [SendspinZero](https://github.com/RealDeco/SendspinZero)
audio player with left, right and S/PDIF RCA jacks. The `names`
parameter makes a base and a lid for each name, with the name on both:

```
just models generate sendspin-audio --want orca --set 'names=["din", "kitchen"]'
```

Put `\n` in a name to break it over two lines: `"paho\noffice"`.

## Parts

* [Seeed Studio XIAO ESP32S3](https://wiki.seeedstudio.com/xiao_esp32s3_getting_started/),
  with its stick-on antenna, up to 20 x 40 mm
* PCM5102A DAC board, 17 x 32.3 mm
* 3 panel-mount RCA jacks with a 7.7 mm thread
* 240 ohm and 110 ohm resistors, and a 100 nF ceramic capacitor, for S/PDIF

## Wiring

The boards are shown from above, as they sit in the case. Dashed lines are
ground, and the numbers on the ESP32 are GPIOs. The only wires that
cross are 3V3 and GND, which both go over the ESP32 near its USB receptacle.

![The wires between the ESP32, the DAC and the three RCA jacks](wiring.svg)

The DAC is silent without these solder bridges. Some boards come with the
front one already joined.

![The solder bridges on the back and the front of the DAC](bridges.svg)

## Assembly

1. Put the RCA jacks in their holes, with the nuts inside. If a nylon washer
   has a shoulder, face the shoulder away from the wall or leave the washer
   off.
2. Clip the antenna's cable onto the ESP32.
3. Press in the ESP32, USB end first, and the DAC, wired end first under the
   two catches. Push the other end of each board down onto its ledges.
4. Stick the antenna to the underside of the lid, lengthwise between the two
   posts and close to the USB end, away from the jacks.
5. Snap the lid on. Its two posts hold down the boards, so keep wires and the
   antenna's cable out from under them: one is over the ESP32's metal shield,
   and the other is over the DAC's 3.5 mm jack.

To open the case, pry the lid up at the notch in the USB end.

## Firmware

Start from SendspinZero's `Sendspin_Zero-NO_Display-Analog.yaml`, and change
these for the XIAO and this wiring:

| Setting | Value |
| --- | --- |
| `i2s_lrclk_pin` | `GPIO4` |
| `i2s_dout_pin` (DAC) | `GPIO5` |
| `i2s_bclk_pin` | `GPIO6` |
| `i2s_dout_pin` (S/PDIF, with `spdif_mode: true`) | `GPIO7` |
| `psram:` `mode` | `octal` |
| `esp32:` `flash_size` | `8MB` |

SendspinZero limits Wi-Fi to `output_power: 8.5dB`. Remove that line to use
the antenna at full power.

The hole that the arrow under "spdif" points to shows the ESP32's user LED, which
should be lit in S/PDIF mode and off in analog mode. It is a plain LED on
`GPIO21`, lit when the pin is low, so replace SendspinZero's `light:` block,
which is for a WS2812.

Running the DAC and S/PDIF from one firmware is untested.
