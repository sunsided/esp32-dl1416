//! Test firmware for a DL1416B display on the ESP32-C3 `SuperMini` perfboard.
//!
//! Shows test patterns in a loop and logs what the display must show over USB.
//!
//! Do not press BOOT while this runs: GPIO9 is an output.

#![no_std]
#![no_main]
#![forbid(unsafe_code)]

use esp_backtrace as _;
use esp_hal::{delay::Delay, main, time::Instant};
use esp_println::println;
use esp32_dl1416::display;
use esp32_dl1416::display::{Display, FIRST, LAST};

esp_bootloader_esp_idf::esp_app_desc!();

/// Time that a text stays on the display, in milliseconds.
const TEXT_MS: u32 = 3_000;

/// Time for each step of the digit check and the data bit walk, in milliseconds.
const STEP_MS: u32 = 1_000;

/// Time for each character of the sweep, in milliseconds.
const SWEEP_MS: u32 = 300;

/// Pairs of characters that the blend test alternates, to see whether the eye merges them.
const BLENDS: [[u8; 2]; 4] = [*b"O-", *b"A.", *b"<>", *b"/\\"];

/// Time between two character changes, per digit from left to right, in microseconds.
///
/// Spans slow to fast, so that one look compares flicker and evenness across rates.
const BLEND_STEP_US: [u64; 4] = [20_000, 5_000, 1_250, 312];

/// Time that each pair of the blend test runs, in milliseconds.
const BLEND_MS: u64 = 6_000;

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

/// Alternates each pair of [`BLENDS`] on all digits, at a different rate per digit.
///
/// A merged pair shows the union of both characters; segments in only one of them light half
/// as long. Fast rates may beat with the display's own multiplexing.
fn blend_characters(display: &mut Display<'_>) {
    for pair in BLENDS {
        println!(
            "Blend: '{}' + '{}', changes per second from left to right: {:?}",
            char::from(pair[0]),
            char::from(pair[1]),
            BLEND_STEP_US.map(|step| 1_000_000 / step)
        );
        alternate(display, pair);
    }
}

/// Alternates `pair` for [`BLEND_MS`], each digit at its rate from [`BLEND_STEP_US`].
fn alternate(display: &mut Display<'_>, pair: [u8; 2]) {
    let start = Instant::now();
    let mut due_us = [0_u64; 4];
    let mut shown = [0_usize; 4];

    while start.elapsed().as_millis() < BLEND_MS {
        let now_us = start.elapsed().as_micros();
        let digits = (0..4).rev().zip(BLEND_STEP_US);

        for ((digit, step_us), (due_us, shown)) in digits.zip(due_us.iter_mut().zip(&mut shown)) {
            if now_us >= *due_us {
                *shown ^= 1;
                display.write(digit, pair[*shown]);
                *due_us += step_us;
            }
        }
    }
}

/// Sets up the display, then repeats all tests.
#[main]
fn main() -> ! {
    let p = esp_hal::init(esp_hal::Config::default());

    // `/WR` must be high before the other lines change, or the display stores junk.
    let mut display = display!(p);

    loop {
        show_text(&mut display, *b"TEST");
        blend_characters(&mut display);
        check_digits(&mut display);
        sweep_characters(&mut display);
        walk_data_bits(&mut display);
        show_text(&mut display, *b"RUST");
    }
}
