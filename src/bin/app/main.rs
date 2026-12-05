//! Main firmware for the ESP32-C3 `SuperMini` perfboard: a DL1416B display and an MPU-6050.
//!
//! At power-up, a pair of eyes looks around, says hi and rolls `TAP TO TOGGLE`, then `DEMO`
//! starts. A tap on any edge of the board switches to the next mode, and the display shows the mode
//! name for a moment:
//!
//! ```mermaid
//! stateDiagram-v2
//!     DEMO --> TILT: tap
//!     TILT --> LEVL: tap
//!     LEVL --> DEMO: tap
//! ```
//!
//! - `DEMO`: `RUST`, `LOVE` and `WOW!` in turn, then all three roll through the display. Now
//!   and then, the eyes look around and blink instead of the second round of words.
//! - `TILT`: pitch and roll from gravity, as `P-12` and `R 03`, in turn. Pitch is positive with
//!   the FORWARD edge up, roll with the RIGHT end down.
//! - `LEVL`: a spirit-level bubble that moves towards the raised end of the display. Left
//!   still for a while, the eyes look around now and then.
//!
//! Upside down, every mode gives way to a random word such as `WTF?` or `HELP`. Without
//! motion for [`IDLE_MS`], the display asks `STILL THERE?` or says `MISS YOU!` now and then, and
//! says `OH, HI!` when someone picks the board up again.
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
    rng::Rng,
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

/// Down component of gravity above which the board counts as upside down, in g: tilted more
/// than 120° from display up.
const UPSIDE_DOWN_G: f32 = 0.5;

/// Down component of gravity below which the board counts as upright again, in g. Lower than
/// [`UPSIDE_DOWN_G`], so that the state does not chatter at the threshold.
const UPRIGHT_G: f32 = 0.25;

/// Time that each word stays while the board is upside down, in milliseconds.
const PANIC_WORD_MS: u64 = 1_000;

/// Change of acceleration between two samples that counts as use of the board, in g. Well
/// above the noise of a board at rest.
const MOTION_G: f32 = 0.05;

/// Time without motion or taps after which the board counts as idle, in milliseconds.
const IDLE_MS: u64 = 120_000;

/// Time without motion or taps after which the level lets the eyes look around now and then,
/// in milliseconds.
const LEVEL_IDLE_MS: u64 = 30_000;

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

    /// Blends in the next sample. Returns how far it was from the smoothed gravity, in g.
    fn update(&mut self, accel_g: [f32; 3]) -> f32 {
        let new = to_body(accel_g);
        let old = self.body_g;
        let [north, east, down] = [
            new.north() - old.north(),
            new.east() - old.east(),
            new.down() - old.down(),
        ];
        let deviation = libm::sqrtf(north * north + east * east + down * down);
        let blend = |old: f32, new: f32| old + SMOOTHING * (new - old);

        self.body_g = NorthEastDown::new(
            blend(old.north(), new.north()),
            blend(old.east(), new.east()),
            blend(old.down(), new.down()),
        );

        deviation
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

    /// Whether the board is upside down, given whether it was before. See [`UPSIDE_DOWN_G`].
    fn is_upside_down(&self, was: bool) -> bool {
        let threshold = if was { UPRIGHT_G } else { UPSIDE_DOWN_G };

        self.body_g.down() > threshold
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
    /// Whether the board is upside down; then the display shows [`Self::panic_word`].
    upside_down: bool,
    /// Word from [`screen::PANIC_WORDS`] while the board is upside down.
    panic_word: Text,
    /// When [`Self::panic_word`] was picked.
    panic_since: Instant,
    /// Picks the words.
    rng: Rng,
    /// Picks the eyes in the intro and the idle messages, so that each power-up differs.
    seed: u64,
    /// Whether the greeting still runs. It times itself from [`Self::mode_start`].
    greeting: bool,
    /// Whether a mode switch by tap shows the mode name first. Not after the greeting.
    show_name: bool,
    /// Last motion or tap.
    last_activity: Instant,
    /// When someone picked up the board after it was idle, while the welcome runs.
    welcome_start: Option<Instant>,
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
            upside_down: false,
            panic_word: screen::PANIC_WORDS[0],
            panic_since: Instant::now(),
            seed: u64::from(Rng::new().random()),
            rng: Rng::new(),
            greeting: true,
            show_name: false,
            last_activity: Instant::now(),
            welcome_start: None,
        }
    }

    /// Handles one sample: taps, then the display, then the log.
    fn step(&mut self, accel_g: [f32; 3]) {
        let moved = self.gravity.update(accel_g) > MOTION_G;
        let tapped = self.taps.update(accel_g);

        if moved || tapped {
            if self.last_activity.elapsed().as_millis() >= IDLE_MS {
                println!("Picked up after idle");
                self.welcome_start = Some(Instant::now());
            }

            self.last_activity = Instant::now();
        }

        if tapped {
            self.next_mode();
        }

        let upside_down = self.gravity.is_upside_down(self.upside_down);
        if upside_down && !self.upside_down {
            println!("Upside down");
            self.pick_panic_word();
        }

        self.upside_down = upside_down;

        let text = self.text();
        if text != self.shown {
            println!("display: '{}'", text.escape_ascii());
            self.display.show(text);
            self.shown = text;
        }

        self.log_angles();
    }

    /// Switches to the next mode.
    fn next_mode(&mut self) {
        self.mode = self.mode.next();
        self.mode_start = Instant::now();
        self.greeting = false;
        self.show_name = true;
        println!("Tap: mode {}", self.mode.name().escape_ascii());
    }

    /// Picks a word from [`screen::PANIC_WORDS`], never the one shown before.
    fn pick_panic_word(&mut self) {
        loop {
            let index = self.rng.random() as usize % screen::PANIC_WORDS.len();
            let word = screen::PANIC_WORDS[index];

            if word != self.panic_word {
                self.panic_word = word;
                self.panic_since = Instant::now();
                return;
            }
        }
    }

    /// What the display must show now, by priority: a random word upside down, the question
    /// when idle, the welcome after idle, the greeting, the mode name after a tap, then the mode
    /// itself.
    fn text(&mut self) -> Text {
        if self.upside_down {
            if self.panic_since.elapsed().as_millis() >= PANIC_WORD_MS {
                self.pick_panic_word();
            }

            return self.panic_word;
        }

        let idle_ms = self.last_activity.elapsed().as_millis();
        if let Some(text) = idle_ms
            .checked_sub(IDLE_MS)
            .and_then(|ms| screen::still_there(ms, self.seed))
        {
            return text;
        }

        if let Some(text) = self.welcome() {
            return text;
        }

        if let Some(text) = self.greeting() {
            return text;
        }

        let mut ms = self.mode_start.elapsed().as_millis();
        if self.show_name {
            let Some(after_name) = ms.checked_sub(NAME_MS) else {
                return self.mode.name();
            };

            ms = after_name;
        }

        match self.mode {
            Mode::Intro => screen::intro(ms, self.seed),
            Mode::Tilt => {
                let (pitch, roll) = self.gravity.pitch_roll();
                screen::angles(ms, pitch, roll)
            }
            Mode::Level => self.level_text(ms),
        }
    }

    /// The level at `ms` milliseconds after the mode started: the bubble, or the eyes now and
    /// then once the board has sat still for [`LEVEL_IDLE_MS`].
    fn level_text(&self, ms: u64) -> Text {
        let still_ms = self.last_activity.elapsed().as_millis();

        match still_ms
            .checked_sub(LEVEL_IDLE_MS)
            .and_then(screen::level_eyes)
        {
            Some(eyes) => eyes,
            None => screen::bubble(ms, self.gravity.along_display()),
        }
    }

    /// The welcome frame while it runs, see [`screen::welcome`].
    fn welcome(&mut self) -> Option<Text> {
        let text = screen::welcome(self.welcome_start?.elapsed().as_millis());
        if text.is_none() {
            self.welcome_start = None;
        }

        text
    }

    /// The greeting frame while it runs. When it ends, restarts the intro from its first word.
    fn greeting(&mut self) -> Option<Text> {
        if !self.greeting {
            return None;
        }

        let text = screen::greeting(self.mode_start.elapsed().as_millis());
        if text.is_none() {
            self.greeting = false;
            self.mode_start = Instant::now();
        }

        text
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
