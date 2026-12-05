# DL1416 + ESP32-C3 + MPU6050 on an Adafruit ¼ Perma-Proto

Board views exported from the layout planner.

| File | Shows |
|---|---|
| `front.svg` | Front (wiring side): ESP32-C3, MPU6050, front wires, capacitors |
| `back.svg` | Back (display side), mirrored as if the board were flipped over its long axis |
| `back-copper.svg` | Back copper only, strips coloured by net, cuts marked with a red ✕ |
| `build/NN-…-front.svg`, `build/NN-…-back.svg` | The board after each build step; parts new in that step are highlighted |

Colours: blue = display data, purple = display control/address, green = IMU (I²C),
red = 5 V, orange = 3V3, dark grey = GND. Dashed outlines are parts on the other side.

Build steps:

1. Strip cuts: B8|C8, H9|I9, H11|I11 (back)
2. Two short back wires under the future ESP: F9→F7 (D2 ← GPIO20), G11→G6 (D1 ← GPIO9)
3. Front power wires; 10 nF at E5/E4; 47 µF on L+3 (+) / L−3
4. Back wires that end beside the ESP: GND bridge (top edge), 3V3 feed (bottom edge), /CE, /CU, D6
5. ESP32-C3 SuperMini, USB down, GPIO0 at D8
6. Data wires on the back: J13→H5 (D0), I14→G4 (D4), J15→F3 (D5)
7. MPU6050 flat at B6–B11, hanging left
8. DL1416 on the back, pin 1 at J3, soldered from the front

GPIO map: 0→D6, 1→SCL, 2→SDA, 3→IMU INT, 4→A1, 5→D5, 6→D4, 7→D0, 8→A0, 9→D1, 10→/WR, 20→D2, 21→D3.
/CE is tied to GND, /CU to 3V3.
