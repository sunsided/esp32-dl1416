//! Test firmware for a DL1416B display on the ESP32-C3 `SuperMini` perfboard.
//!
//! Shows test patterns in a loop and logs what the display must show over USB. `/CE` is wired
//! to GND and `/CU` to 3.3 V, so each write stores a character.
//!
//! Do not press BOOT while this runs: GPIO9 is an output.

#![no_std]
#![no_main]
#![forbid(unsafe_code)]

use esp_backtrace as _;
use esp_hal::{
    delay::Delay,
    gpio::{Level, Output, OutputConfig, OutputPin},
    main,
};
use esp_println::println;

esp_bootloader_esp_idf::esp_app_desc!();

/// Wait after each step of a write cycle, in microseconds. The display needs 0.3 µs at most.
const WRITE_STEP_US: u32 = 2;

/// Time that a text stays on the display, in milliseconds.
const TEXT_MS: u32 = 3_000;

/// Time for each step of the digit check and the data bit walk, in milliseconds.
const STEP_MS: u32 = 1_000;

/// Time for each character of the sweep, in milliseconds.
const SWEEP_MS: u32 = 300;

/// First character that the display knows.
const FIRST: u8 = 0x20;

/// Last character that the display knows.
const LAST: u8 = 0x5F;

/// Converts an ASCII character to a code that the display knows, or to a space.
const fn encode(character: u8) -> u8 {
    match character.to_ascii_uppercase() {
        code @ FIRST..=LAST => code,
        _ => b' ',
    }
}

const _: () = {
    assert!(encode(b'a') == b'A');
    assert!(encode(b'_') == b'_');
    assert!(encode(b'{') == b' ');
    assert!(encode(0x1F) == b' ');
    assert!(encode(0xFF) == b' ');
};

/// DL1416B display on GPIO outputs.
struct Display<'d> {
    /// Write strobe `/WR`, active low.
    write: Output<'d>,
    /// Digit select lines A0 and A1.
    address: [Output<'d>; 2],
    /// Data lines D0 to D6.
    data: [Output<'d>; 7],
}

impl Display<'_> {
    /// Writes one character to a digit, from 0 (right) to 3 (left).
    fn write(&mut self, digit: u8, character: u8) {
        let delay = Delay::new();

        set_bits(&mut self.address, digit);
        set_bits(&mut self.data, encode(character));
        delay.delay_micros(WRITE_STEP_US);

        self.write.set_low();
        delay.delay_micros(WRITE_STEP_US);

        self.write.set_high();
        delay.delay_micros(WRITE_STEP_US);
    }

    /// Shows four characters, the first one on the left.
    fn show(&mut self, text: [u8; 4]) {
        for (digit, character) in (0..4).rev().zip(text) {
            self.write(digit, character);
        }
    }
}

/// Sets each line to its bit of `value`, the lowest bit first.
fn set_bits(lines: &mut [Output<'_>], value: u8) {
    for (bit, line) in (0..8).zip(lines) {
        line.set_level(Level::from((value >> bit) & 1 == 1));
    }
}

/// Shows a text for [`TEXT_MS`].
fn show_text(display: &mut Display<'_>, text: [u8; 4]) {
    println!("Text: {}", text.escape_ascii());
    display.show(text);
    Delay::new().delay_millis(TEXT_MS);
}

/// Shows an `8` on one digit at a time, from left to right. Tests A0 and A1.
fn check_digits(display: &mut Display<'_>) {
    for lit in (0..4).rev() {
        println!("Digit check: '8' on digit {lit} only (0 = right)");

        for digit in 0..4 {
            display.write(digit, if digit == lit { b'8' } else { b' ' });
        }

        Delay::new().delay_millis(STEP_MS);
    }
}

/// Shows each character on all digits. A bad data line gives wrong or repeated characters.
fn sweep_characters(display: &mut Display<'_>) {
    for code in FIRST..=LAST {
        println!("Sweep: 0x{code:02X} '{}'", char::from(code));
        display.show([code; 4]);
        Delay::new().delay_millis(SWEEP_MS);
    }
}

/// Shows `@` on the left half, and on the right half the character that differs in one bit.
///
/// If both halves are the same, that data line is bad. D5 and D6 have no such character:
/// in each valid code, exactly one of them is high. The sweep tests these two.
fn walk_data_bits(display: &mut Display<'_>) {
    let base = b'@';

    for bit in 0..7 {
        let code = base ^ (1 << bit);

        if !(FIRST..=LAST).contains(&code) {
            println!("Data bit D{bit}: skipped, no valid character (see the sweep)");
            continue;
        }

        let text = [base, base, code, code];
        println!("Data bit D{bit}: {}", text.escape_ascii());
        display.show(text);
        Delay::new().delay_millis(STEP_MS);
    }
}

/// Makes a pin a push-pull output that starts low.
fn low<'d>(pin: impl OutputPin + 'd) -> Output<'d> {
    Output::new(pin, Level::Low, OutputConfig::default())
}

/// Sets up the display, then repeats all tests.
#[main]
fn main() -> ! {
    let p = esp_hal::init(esp_hal::Config::default());

    // `/WR` must be high before the other lines change, or the display stores junk.
    let write = Output::new(p.GPIO10, Level::High, OutputConfig::default());
    let mut display = Display {
        write,
        address: [low(p.GPIO8), low(p.GPIO4)],
        data: [
            low(p.GPIO7),
            low(p.GPIO9),
            low(p.GPIO20),
            low(p.GPIO21),
            low(p.GPIO6),
            low(p.GPIO5),
            low(p.GPIO0),
        ],
    };

    loop {
        show_text(&mut display, *b"TEST");
        check_digits(&mut display);
        sweep_characters(&mut display);
        walk_data_bits(&mut display);
        show_text(&mut display, *b"RUST");
    }
}
