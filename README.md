# DL1416 + ESP32-C3 + MPU6050 on a ¼ Perma-Proto

[![CI](https://github.com/sunsided/esp32-dl1416/actions/workflows/ci.yml/badge.svg)](https://github.com/sunsided/esp32-dl1416/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/badge/MSRV-1.95-blue)](https://github.com/sunsided/esp32-dl1416/blob/main/Cargo.toml)
[![License](https://img.shields.io/badge/license-EUPL--1.2-blue)](#license)
[![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-success.svg)](https://github.com/rust-secure-code/safety-dance/)

A Siemens DL1416 16-segment display, an ESP32-C3 SuperMini and an MPU6050 IMU on an
Adafruit ¼ Perma-Proto board, with bare-metal Rust firmware on [esp-hal], the [mpu6050-ng]
driver and [coordinate-frame]. Tap an edge of the board to switch between a demo, an
inclinometer and a spirit level.

<p align="center">
  <img src="docs/images/demo-eyes.webp" width="360" alt="The display shows RUST and LOVE, a pair of eyes looks around and blinks, then RUST LOVE WOW! rolls through">
  <img src="docs/images/upside-down.jpg" width="360" alt="The board held upside down; the display reads HUH?">
</p>

## Firmware

| Binary         | What it does                                                                                     |
|----------------|--------------------------------------------------------------------------------------------------|
| `app`          | Main firmware: the modes below.                                                                  |
| `display-test` | Display bring-up: digit and data-line checks, a character sweep, blend and period tests.        |
| `imu`          | MPU6050 bring-up: logs acceleration, angular rate, temperature and tilt 10 times per second.    |
| `gpio-walk`    | Wiring check before the display and IMU are fitted. Do not run it with them in place.            |

Flash and open the USB log (`espflash` must be installed):

```sh
cargo run --release --bin app
```

`cargo run` without `--bin` starts `display-test`. Logs go over the native USB
(USB-Serial-JTAG), because GPIO20 and GPIO21 (UART0) drive the display.

Flashing needs no buttons: espflash resets the chip into its ROM bootloader through the
built-in USB-Serial-JTAG, even when the firmware hangs. If the board does not show up on
USB, use the BOOT button: hold BOOT, tap RESET (or plug in USB), release BOOT, then flash.
Press BOOT only while the chip is in reset or unpowered: GPIO9 also drives DL1416 D1, and
BOOT shorts it to GND.

### Modes of `app`

A tap on any edge of the board switches to the next mode, and the display shows its name for
a second.

- **`DEMO`**: `RUST`, `LOVE` and `WOW!` in turn, then the words roll through. Every third roll is
  `TAP TO TOGGLE`, and now and then a pair of eyes (`O.O`) looks around and blinks.
- **`TILT`**: pitch and roll from gravity, as `P-12` and `R 03` in turn. Pitch is positive with
  the edge at the tops of the letters up, roll with the right end down.
- **`LEVL`**: a spirit-level bubble in half-digit steps of 0.5°. Dead level blinks ` ][ `;
  past ±1.75°, an arrow points to the raised end, and blinks past 50°.

<p align="center">
  <img src="docs/images/modes-tilt-level.webp" width="320" alt="A tap switches from DEMO to TILT, which shows pitch and roll; another tap switches to LEVL, where arrows and the bubble follow the tilt">
</p>

At power-up, the eyes look around, say `HI` and roll `TAP TO TOGGLE`. Upside down, every mode
gives way to `WTF?`, `HELP`, `HUH?` and friends. Left alone for 2 minutes, the board asks
`STILL THERE?` or says `MISS YOU!`, and `OH, HI!` when picked up again.

## Hardware

| Part                     | Notes                                                                       |
|--------------------------|-----------------------------------------------------------------------------|
| Siemens DL1416           | 4 digits, 16 segments, ASCII 0x20–0x5F. On the back of the board.           |
| ESP32-C3 SuperMini       | All 13 free GPIOs are in use. USB-C for power, flashing and logs.           |
| MPU6050 module          | Runs on 5 V through its own regulator; 1 kΩ pull-ups on SDA and SCL.        |
| Adafruit ¼ Perma-Proto   | Strip cuts at B8\|C8, H9\|I9 and H11\|I11.                                  |
| 10 nF, 47 µF             | Decoupling, at E5/E4 and L±3.                                               |

### Board layout

Colours: blue is display data, purple display control and address, green the IMU (I²C), red
5 V, orange 3V3, dark grey GND. Dashed outlines are parts on the other side.

| Front (wiring side) | Back (display side) | Back copper |
|---|---|---|
| ![Front of the board](docs/board/front.svg) | ![Back of the board, mirrored](docs/board/back.svg) | ![Copper strips of the back, coloured by net, cuts marked](docs/board/back-copper.svg) |

The back views are mirrored, as if the board were flipped over its long axis.
[`docs/board`](docs/board/README.md) has the build in 8 steps, with a front and back view of
the board after each one.

<p align="center">
  <img src="docs/images/perma-proto-front.jpg" width="480" alt="The wiring side of the finished board: ESP32-C3 SuperMini with USB-C cable, MPU6050 module and capacitor">
</p>

### Wiring

| GPIO | Signal          | GPIO | Signal         |
|------|-----------------|------|----------------|
| 0    | DL1416 D6       | 7    | DL1416 D0      |
| 1    | MPU6050 SCL     | 8    | DL1416 A0, LED |
| 2    | MPU6050 SDA     | 9    | DL1416 D1, BOOT|
| 3    | MPU6050 INT     | 10   | DL1416 /WR     |
| 4    | DL1416 A1       | 20   | DL1416 D2      |
| 5    | DL1416 D5       | 21   | DL1416 D3      |
| 6    | DL1416 D4       |      |                |

/CE is tied to GND and /CU to 3V3. GPIO2, 8 and 9 are strapping pins; see
[Firmware](#firmware) for when BOOT (GPIO9) is safe to press.

## Notes

- **Display glyphs differ from the [DL1416B datasheet](docs/datasheet/DL1416B.PDF)** for punctuation:
  `.` and `!` light the bottom-left half bar, not the decimal point; `<` and `>` carry a bar
  underneath, while `(` and `)` look like plain `<` and `>`. No code seems to reach the decimal
  point.
- **Blending:** alternating two characters on a digit at 200 changes per second or more merges
  them into their union, at even brightness. 50 per second flickers.
- **IMU:** read through [mpu6050-ng]. The module pulls AD0 high, so the MPU6050 answers at 0x69. It is mounted with X to
  the back, Y to the left and Z down (`SouthWestDown` in [coordinate-frame]). The offset and
  scale per axis in `src/bin/app/main.rs` were measured on this module, with each face of the
  board up in turn; another module needs its own.

## History

I had this display lying around for ages, not knowing what it was, let alone what it could do.
To find out, I first tried it in [dl1516b-mcp23017], on an Arduino MKR WiFi 1010 that happened
to be wired up already, with an MCP23017 port expander to drive the display.

<p align="center">
  <img src="docs/images/breadboard-prototype.jpg" width="480" alt="Breadboard prototype with port expander, many jumper wires and the DL1416 showing RUST">
  <img src="docs/images/first-crab-rust.webp" width="240" alt="The first animation: CRAB and RUST in turn">
</p>

While doing that, I realized that I had broken a pin off the display (in my defense, this is
the non-B DL1416 from 1977, so it was 49 years old at the time), and I decided that the only
way forward was to solder it to a perfboard. From there it only followed naturally that
it pairs perfectly fine with an ESP32-C3 SuperMini for processing power and connectivity, and
an MPU6050 for sensing gravity. Science, alright?

## License

Licensed under the [European Union Public Licence v. 1.2](LICENSE) (EUPL-1.2), except for the
DL1416B datasheet in [`docs/datasheet`](docs/datasheet), which remains Siemens' work.

Contributions are licensed under the same terms; see [CONTRIBUTING.md](CONTRIBUTING.md) for the
checks a change needs.

[esp-hal]: https://github.com/esp-rs/esp-hal
[coordinate-frame]: https://github.com/sunsided/coordinate-frame
[mpu6050-ng]: https://github.com/sunsided/mpu6050
[dl1516b-mcp23017]: https://github.com/sunsided/dl1516b-mcp23017
