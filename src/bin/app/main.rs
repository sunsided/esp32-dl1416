//! Main firmware for the ESP32-C3 `SuperMini` perfboard: a DL1416B display and an MPU-6050.
//!
//! A tap on any edge of the board switches to the next mode, and the display shows the mode
//! name for a moment:
//!
//! ```mermaid
//! stateDiagram-v2
//!     DEMO --> TILT: tap
//!     TILT --> LEVL: tap
//!     LEVL --> DEMO: tap
//! ```
//!
//! - `DEMO`: `RUST`, `LOVE` and `WOW!` in turn, then all three roll through the display.
//! - `TILT`: pitch and roll from gravity, as `P-12` and `R 03`, in turn. Pitch is positive with
//!   the FORWARD edge up, roll with the RIGHT end down.
//! - `LEVL`: a spirit-level bubble that moves towards the raised end of the display.
//!
//! Logs taps, mode changes and the angles over USB.

#![no_std]
#![no_main]
#![forbid(unsafe_code)]

mod screen;
mod tap;

use coordinate_frame::{NorthEastDown, SouthWestDown};
use esp_backtrace as _;
use esp_hal::{
    delay::Delay,
    gpio::Input,
    main,
    time::{Duration, Instant},
};
use esp_println::println;
use esp32_dl1416::{
    display,
    display::Display,
    imu::{self, Imu},
};
use screen::{Mode, Text};
use tap::TapDetector;

esp_bootloader_esp_idf::esp_app_desc!();

/// Time that the display shows the name of a new mode, in milliseconds.
const NAME_MS: u64 = 1_000;

/// Weight of each new sample in the smoothed gravity: about 0.1 s at 100 Hz.
const SMOOTHING: f32 = 0.1;

/// Accelerometer offset per sensor axis, in g: the reading at 0 g.
///
/// Measured on this module with each of the six faces of the board up in turn.
const ACCEL_OFFSET_G: [f32; 3] = [0.0145, -0.0085, 0.112];

/// Accelerometer scale per sensor axis: the reading per g, after the offset. Same measurement as
/// [`ACCEL_OFFSET_G`].
const ACCEL_SCALE: [f32; 3] = [1.0025, 1.0015, 1.012];

/// Time between two log lines of the angles.
const LOG_INTERVAL: Duration = Duration::from_secs(1);

/// Gravity in the body frame of the board, smoothed against vibration.
///
/// The body frame is NED read as forward, right, down: north is FORWARD (towards the tips of the
/// letters), east is RIGHT (the reading direction) and down is DOWN (from the display towards
/// the MCU). The MPU-6050 is mounted with X to the BACK, Y to the LEFT and Z DOWN.
struct Gravity {
    /// Smoothed, calibrated acceleration in g. At rest, +1 g points up.
    body_g: NorthEastDown<f32>,
}

impl Gravity {
    /// Starts from one sample.
    fn new(accel_g: [f32; 3]) -> Self {
        Self {
            body_g: to_body(accel_g),
        }
    }

    /// Blends in the next sample.
    fn update(&mut self, accel_g: [f32; 3]) {
        let new = to_body(accel_g);
        let old = self.body_g;
        let blend = |old: f32, new: f32| old + SMOOTHING * (new - old);

        self.body_g = NorthEastDown::new(
            blend(old.north(), new.north()),
            blend(old.east(), new.east()),
            blend(old.down(), new.down()),
        );
    }

    /// Pitch and roll in degrees, valid at rest only.
    ///
    /// Pitch is positive with the FORWARD edge up, roll is positive with the RIGHT end down.
    fn pitch_roll(&self) -> (f32, f32) {
        let (forward, right, down) = (self.body_g.north(), self.body_g.east(), self.body_g.down());
        let pitch = libm::atan2f(forward, libm::sqrtf(right * right + down * down));
        let roll = libm::atan2f(-right, -down);

        (pitch.to_degrees(), roll.to_degrees())
    }

    /// Tilt of the display axis in degrees, positive when the RIGHT end is up.
    ///
    /// Works with the board flat or standing on its FORWARD or BACK edge.
    fn along_display(&self) -> f32 {
        let (forward, right, down) = (self.body_g.north(), self.body_g.east(), self.body_g.down());

        libm::atan2f(right, libm::sqrtf(forward * forward + down * down)).to_degrees()
    }
}

/// Calibrates a sensor sample with [`ACCEL_OFFSET_G`] and [`ACCEL_SCALE`], then turns it into
/// the body frame.
fn to_body(accel_g: [f32; 3]) -> NorthEastDown<f32> {
    let [x, y, z] =
        [0, 1, 2].map(|axis| (accel_g[axis] - ACCEL_OFFSET_G[axis]) / ACCEL_SCALE[axis]);

    SouthWestDown::new(x, y, z).to_ned()
}

/// State of the firmware between two samples.
struct App<'d> {
    /// The display.
    display: Display<'d>,
    /// Text on the display, to skip writes that change nothing.
    shown: Text,
    /// Current mode.
    mode: Mode,
    /// When the current mode started.
    mode_start: Instant,
    /// Finds taps that switch the mode.
    taps: TapDetector,
    /// Smoothed gravity, for the angles.
    gravity: Gravity,
    /// When the angles were last logged.
    last_log: Instant,
}

impl<'d> App<'d> {
    /// Starts in [`Mode::Intro`], with gravity from the first sample.
    fn new(display: Display<'d>, accel_g: [f32; 3]) -> Self {
        Self {
            display,
            shown: *b"    ",
            mode: Mode::Intro,
            mode_start: Instant::now(),
            taps: TapDetector::new(),
            gravity: Gravity::new(accel_g),
            last_log: Instant::now(),
        }
    }

    /// Handles one sample: taps, then the display, then the log.
    fn step(&mut self, accel_g: [f32; 3]) {
        self.gravity.update(accel_g);

        if self.taps.update(accel_g) {
            self.next_mode();
        }

        let text = self.text();
        if text != self.shown {
            self.display.show(text);
            self.shown = text;
        }

        self.log_angles();
    }

    /// Switches to the next mode.
    fn next_mode(&mut self) {
        self.mode = self.mode.next();
        self.mode_start = Instant::now();
        println!("Tap: mode {}", self.mode.name().escape_ascii());
    }

    /// What the display must show now: the mode name first, then the mode itself.
    fn text(&self) -> Text {
        let elapsed_ms = self.mode_start.elapsed().as_millis();
        let Some(ms) = elapsed_ms.checked_sub(NAME_MS) else {
            return self.mode.name();
        };

        match self.mode {
            Mode::Intro => screen::intro(ms),
            Mode::Tilt => {
                let (pitch, roll) = self.gravity.pitch_roll();
                screen::angles(ms, pitch, roll)
            }
            Mode::Level => screen::bubble(ms, self.gravity.along_display()),
        }
    }

    /// Logs the angles once per [`LOG_INTERVAL`].
    fn log_angles(&mut self) {
        if self.last_log.elapsed() < LOG_INTERVAL {
            return;
        }

        self.last_log = Instant::now();
        let (pitch, roll) = self.gravity.pitch_roll();
        let body = self.gravity.body_g;
        println!(
            "forward {:+.3} right {:+.3} down {:+.3} g | pitch {pitch:+6.1} roll {roll:+6.1} \
             along {:+6.1} deg",
            body.north(),
            body.east(),
            body.down(),
            self.gravity.along_display()
        );
    }
}

/// Waits for the next sample and returns its acceleration in g. Logs a missing pulse or a bus
/// error.
fn next_accel(imu: &mut Imu<'_>, int: &Input<'_>) -> Option<[f32; 3]> {
    if !imu::wait_for_data(int) {
        println!("WARNING: no data-ready pulse on INT (GPIO3)");
    }

    match imu.read_sample() {
        Ok(sample) => Some(sample.accel_g),
        Err(error) => {
            println!("ERROR: read failed: {error:?}");
            None
        }
    }
}

/// Shows `text` and logs `message`, then stops.
fn halt(display: &mut Display<'_>, text: Text, message: impl core::fmt::Display) -> ! {
    display.show(text);
    println!("ERROR: {message}");

    loop {
        Delay::new().delay_millis(1_000);
    }
}

/// Brings up the display and the MPU-6050, then runs the modes forever.
#[main]
fn main() -> ! {
    let p = esp_hal::init(esp_hal::Config::default());
    let mut display = display!(p);
    display.show(Mode::Intro.name());

    let (mut imu, int) = match imu::connect(p.I2C0, p.GPIO2, p.GPIO1, p.GPIO3) {
        Ok(connection) => connection,
        Err(error) => halt(&mut display, *b"IMU?", error),
    };

    let first = loop {
        if let Some(accel_g) = next_accel(&mut imu, &int) {
            break accel_g;
        }
    };

    let mut app = App::new(display, first);
    println!("Ready: tap an edge of the board to switch modes");

    loop {
        if let Some(accel_g) = next_accel(&mut imu, &int) {
            app.step(accel_g);
        }
    }
}
