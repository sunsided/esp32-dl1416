//! GPIO walk test for the ESP32-C3 `SuperMini` perfboard.
//!
//! Each round first checks all lines for shorts, then drives one GPIO HIGH at a time so that
//! its board hole can be metered. Any key on the USB serial console advances to the next GPIO.
//!
//! Run this only while the DL1416B and the MPU6050 are not fitted.

#![no_std]
#![no_main]
#![forbid(unsafe_code)]

use core::fmt;

use esp_backtrace as _;
use esp_hal::{
    Blocking,
    delay::Delay,
    gpio::{DriveMode, DriveStrength, Flex, Level, OutputConfig, Pin, Pull},
    main,
    time::{Duration, Instant},
    usb::usb_serial_jtag::UsbSerialJtag,
};
use esp_println::println;

esp_bootloader_esp_idf::esp_app_desc!();

/// Number of GPIOs under test.
const LINE_COUNT: usize = 13;

/// Time after which the walk advances without a keypress.
const STEP_TIMEOUT: Duration = Duration::from_secs(5);

/// Time for a line to settle before it is read, in milliseconds.
const SETTLE_MS: u32 = 1;

/// GPIO of the BOOT button, which shorts the line to GND when pressed.
const BOOT_GPIO: u8 = 9;

/// Strapping pins, which may have a pull-up (or the LED) on the `SuperMini` itself.
const STRAPPING_GPIOS: [u8; 3] = [2, 8, BOOT_GPIO];

/// A GPIO and the board hole it is wired to.
struct Line<'d> {
    /// Driver for the GPIO.
    pin: Flex<'d>,
    /// GPIO number.
    gpio: u8,
    /// Perfboard coordinate to meter.
    hole: &'static str,
    /// Display pin or function at that hole.
    signal: &'static str,
}

impl<'d> Line<'d> {
    /// Takes over `pin`, leaving its output disabled.
    fn new(pin: impl Pin + 'd, hole: &'static str, signal: &'static str) -> Self {
        Self {
            gpio: pin.number(),
            pin: Flex::new(pin),
            hole,
            signal,
        }
    }

    /// Makes the line an input with pull-down, ready to be driven push-pull by the short test.
    fn release(&mut self) {
        self.pin.set_output_enable(false);
        self.pin
            .apply_output_config(&output_config().with_pull(Pull::Down));
        self.pin.set_input_enable(true);
    }

    /// Makes the line an output at LOW.
    ///
    /// The BOOT line is open-drain with a pull-up, so pressing the button cannot short a HIGH.
    fn drive_low(&mut self) {
        let config = if self.gpio == BOOT_GPIO {
            output_config()
                .with_drive_mode(DriveMode::OpenDrain)
                .with_pull(Pull::Up)
        } else {
            output_config()
        };

        self.pin.set_low();
        self.pin.apply_output_config(&config);
        self.pin.set_output_enable(true);
    }
}

impl fmt::Display for Line<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "GPIO {} -> hole {} ({})",
            self.gpio, self.hole, self.signal
        )
    }
}

/// Wiring fault found by driving one line and reading another, or the same one.
#[derive(Clone, Copy)]
enum Fault {
    /// The driven line stays LOW.
    ShortToGround,
    /// The driven line stays HIGH.
    ShortToSupply,
    /// Another line follows the driven one.
    Bridge,
}

/// Judges a line by its levels while the driven line was HIGH and then LOW.
///
/// `is_driven` tells whether the line is the driven one itself. A line that is not driven and
/// reads HIGH both times has a pull-up, not a bridge to the driven line.
const fn diagnose(is_driven: bool, when_high: bool, when_low: bool) -> Option<Fault> {
    match (is_driven, when_high, when_low) {
        (true, false, _) => Some(Fault::ShortToGround),
        (true, true, true) => Some(Fault::ShortToSupply),
        (false, true, false) => Some(Fault::Bridge),
        _ => None,
    }
}

const _: () = {
    assert!(diagnose(true, true, false).is_none());
    assert!(matches!(
        diagnose(true, false, false),
        Some(Fault::ShortToGround)
    ));
    assert!(matches!(
        diagnose(true, true, true),
        Some(Fault::ShortToSupply)
    ));
    assert!(diagnose(false, false, false).is_none());
    assert!(diagnose(false, true, true).is_none());
    assert!(matches!(diagnose(false, true, false), Some(Fault::Bridge)));
};

/// Output settings shared by all lines: weakest drive, to limit the current into a short.
fn output_config() -> OutputConfig {
    OutputConfig::default().with_drive_strength(DriveStrength::_5mA)
}

/// Reads all lines after they have settled.
fn read_levels(lines: &[Line<'_>; LINE_COUNT]) -> [bool; LINE_COUNT] {
    Delay::new().delay_millis(SETTLE_MS);

    lines.each_ref().map(|line| line.pin.is_high())
}

/// Drives one line to `level` and reads all of them.
fn drive_and_read(
    lines: &mut [Line<'_>; LINE_COUNT],
    driven: usize,
    level: Level,
) -> [bool; LINE_COUNT] {
    lines[driven].pin.set_level(level);
    lines[driven].pin.set_output_enable(true);

    read_levels(lines)
}

/// Reports lines that read HIGH with nothing driven, and returns the number of faults.
fn check_idle(lines: &[Line<'_>; LINE_COUNT]) -> usize {
    let mut faults = 0;

    for (line, is_high) in lines.iter().zip(read_levels(lines)) {
        if !is_high {
            continue;
        }

        if STRAPPING_GPIOS.contains(&line.gpio) {
            println!("  expected: {line} idles HIGH (on-board pull-up)");
        } else {
            println!("  ERROR: {line} idles HIGH");
            faults += 1;
        }
    }

    faults
}

/// Drives one line HIGH and LOW, reports what follows it, and returns the number of faults.
fn check_driven(lines: &mut [Line<'_>; LINE_COUNT], driven: usize) -> usize {
    let when_high = drive_and_read(lines, driven, Level::High);
    let when_low = drive_and_read(lines, driven, Level::Low);
    lines[driven].pin.set_output_enable(false);

    let source = &lines[driven];
    let mut faults = 0;

    for (i, line) in lines.iter().enumerate() {
        let Some(fault) = diagnose(i == driven, when_high[i], when_low[i]) else {
            continue;
        };

        faults += 1;
        match fault {
            Fault::ShortToGround => println!("  ERROR: {line} is shorted to GND"),
            Fault::ShortToSupply => println!("  ERROR: {line} is shorted to 3.3 V"),
            Fault::Bridge => println!("  ERROR: {line} follows {source}"),
        }
    }

    faults
}

/// Checks every line for shorts to the other lines, GND and 3.3 V.
fn short_test(lines: &mut [Line<'_>; LINE_COUNT]) {
    println!("Short test (do not press BOOT)");
    lines.iter_mut().for_each(Line::release);

    let mut faults = check_idle(lines);
    for driven in 0..LINE_COUNT {
        faults += check_driven(lines, driven);
    }

    println!("Short test done, {faults} error(s)");
}

/// Drives one line HIGH at a time, with the others LOW.
fn walk(lines: &mut [Line<'_>; LINE_COUNT], console: &mut UsbSerialJtag<'_, Blocking>) {
    println!("Walk test (any key: next GPIO)");
    lines.iter_mut().for_each(Line::drive_low);

    for line in lines {
        line.pin.set_high();
        println!("{line} HIGH");
        wait_for_key(console);
        line.pin.set_low();
    }
}

/// Waits for a keypress or [`STEP_TIMEOUT`].
fn wait_for_key(console: &mut UsbSerialJtag<'_, Blocking>) {
    let start = Instant::now();

    while start.elapsed() < STEP_TIMEOUT {
        if console.read_byte().is_ok() {
            // Enter may send CR and LF, which must count as one keypress.
            while console.read_byte().is_ok() {}

            return;
        }
    }
}

/// Alternates between the short test and the walk test.
#[main]
fn main() -> ! {
    let p = esp_hal::init(esp_hal::Config::default());
    let mut console = UsbSerialJtag::new(p.USB_DEVICE);
    let mut lines = [
        Line::new(p.GPIO8, "J12", "DL pin 10, A0"),
        Line::new(p.GPIO0, "A3", "DL pin 20, D6"),
        Line::new(p.GPIO1, "B9", "IMU SCL"),
        Line::new(p.GPIO2, "B10", "IMU SDA"),
        Line::new(p.GPIO3, "B11", "IMU INT"),
        Line::new(p.GPIO4, "A12", "DL pin 11, A1"),
        Line::new(p.GPIO5, "J3", "DL pin 1, D5"),
        Line::new(p.GPIO6, "J4", "DL pin 2, D4"),
        Line::new(p.GPIO7, "J5", "DL pin 3, D0"),
        Line::new(p.GPIO9, "J6", "DL pin 4, D1"),
        Line::new(p.GPIO10, "J10", "DL pin 8, /WR"),
        Line::new(p.GPIO20, "J7", "DL pin 5, D2"),
        Line::new(p.GPIO21, "J8", "DL pin 6, D3"),
    ];

    loop {
        short_test(&mut lines);
        walk(&mut lines, &mut console);
    }
}
