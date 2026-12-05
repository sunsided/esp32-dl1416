//! DL1416B display on GPIO outputs.
//!
//! `/CE` is wired to GND and `/CU` to 3.3 V, so each write stores a character. GPIO9 (D1) is
//! also the BOOT button: do not press it while the display is in use.

use esp_hal::delay::Delay;
use esp_hal::gpio::{AnyPin, Level, Output, OutputConfig, OutputPin};

/// Wait after each step of a write cycle, in microseconds. The display needs 0.3 µs at most.
const WRITE_STEP_US: u32 = 2;

/// First character that the display knows.
pub const FIRST: u8 = 0x20;

/// Last character that the display knows.
pub const LAST: u8 = 0x5F;

/// Converts an ASCII character to a code that the display knows, or to a space.
#[must_use]
pub const fn encode(character: u8) -> u8 {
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

/// Creates the [`Display`] from the peripherals, with the wiring of the perfboard.
///
/// Call it first after `esp_hal::init`: it sets `/WR` high before the other lines change.
#[macro_export]
macro_rules! display {
    ($peripherals:expr) => {
        $crate::display::Display::new(
            $peripherals.GPIO10,
            [$peripherals.GPIO8.into(), $peripherals.GPIO4.into()],
            [
                $peripherals.GPIO7.into(),
                $peripherals.GPIO9.into(),
                $peripherals.GPIO20.into(),
                $peripherals.GPIO21.into(),
                $peripherals.GPIO6.into(),
                $peripherals.GPIO5.into(),
                $peripherals.GPIO0.into(),
            ],
        )
    };
}

/// DL1416B display on GPIO outputs.
pub struct Display<'d> {
    /// Write strobe `/WR`, active low.
    write: Output<'d>,
    /// Digit select lines A0 and A1.
    address: [Output<'d>; 2],
    /// Data lines D0 to D6.
    data: [Output<'d>; 7],
}

impl<'d> Display<'d> {
    /// Makes all lines push-pull outputs. Sets `/WR` high first, so that the display stores no
    /// junk while the other lines change.
    ///
    /// The lines stay outputs: the display pulls its inputs up to 5 V.
    pub fn new(
        write: impl OutputPin + 'd,
        address: [AnyPin<'d>; 2],
        data: [AnyPin<'d>; 7],
    ) -> Self {
        let write = Output::new(write, Level::High, OutputConfig::default());

        Self {
            write,
            address: address.map(low),
            data: data.map(low),
        }
    }

    /// Writes one character to a digit, from 0 (right) to 3 (left).
    pub fn write(&mut self, digit: u8, character: u8) {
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
    pub fn show(&mut self, text: [u8; 4]) {
        for (digit, character) in (0..4).rev().zip(text) {
            self.write(digit, character);
        }
    }
}

/// Makes a pin a push-pull output that starts low.
fn low(pin: AnyPin<'_>) -> Output<'_> {
    Output::new(pin, Level::Low, OutputConfig::default())
}

/// Sets each line to its bit of `value`, the lowest bit first.
fn set_bits(lines: &mut [Output<'_>], value: u8) {
    for (bit, line) in (0..8).zip(lines) {
        line.set_level(Level::from((value >> bit) & 1 == 1));
    }
}
