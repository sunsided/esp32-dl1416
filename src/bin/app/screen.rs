//! What the display shows in each mode.

/// Four characters for the display, the first one on the left.
pub type Text = [u8; 4];

/// Number of digits of the display.
const DIGITS: usize = 4;

/// Words of the intro, each shown for [`WORD_MS`].
const WORDS: [Text; 3] = [*b"RUST", *b"LOVE", *b"WOW!"];

/// Time that each word of the intro stays, in milliseconds.
const WORD_MS: u64 = 1_000;

/// Number of words shown before the text rolls: all of [`WORDS`], twice.
const WORD_STEPS: u64 = 2 * WORDS.len() as u64;

/// Text that rolls through the display after the words, entering from the right.
const ROLL: &[u8] = b"    RUST LOVE WOW!    ";

/// Time for each step of the roll, in milliseconds.
const ROLL_MS: u64 = 300;

/// Time that each of pitch and roll stays in the tilt mode, in milliseconds.
const ANGLE_MS: u64 = 1_500;

/// Tilt that moves the bubble by half a digit, in degrees.
const BUBBLE_STEP_DEG: f32 = 0.5;

/// Furthest bubble position from the middle, in half digits: the bubble then sits on an end digit.
const BUBBLE_REACH: i32 = 3;

/// What the display shows. A tap cycles through the modes in declaration order.
#[derive(Clone, Copy)]
pub enum Mode {
    /// `RUST`, `LOVE` and `WOW!` in turn, then all roll through, see [`intro`].
    Intro,
    /// Pitch and roll in turn, in degrees, see [`angles`].
    Tilt,
    /// A spirit-level bubble, see [`bubble`].
    Level,
}

impl Mode {
    /// The mode after this one, wrapping around.
    pub const fn next(self) -> Self {
        match self {
            Self::Intro => Self::Tilt,
            Self::Tilt => Self::Level,
            Self::Level => Self::Intro,
        }
    }

    /// Name that the display shows when the mode starts.
    pub const fn name(self) -> Text {
        match self {
            Self::Intro => *b"DEMO",
            Self::Tilt => *b"TILT",
            Self::Level => *b"LEVL",
        }
    }
}

/// Intro at `ms` milliseconds after it started: the words in turn, then the roll, repeating.
pub const fn intro(ms: u64) -> Text {
    let words_ms = WORD_STEPS * WORD_MS;
    let roll_steps = (ROLL.len() - DIGITS + 1) as u64;
    let t = ms % (words_ms + roll_steps * ROLL_MS);

    if t < words_ms {
        WORDS[(t / WORD_MS % WORDS.len() as u64) as usize]
    } else {
        window(ROLL, ((t - words_ms) / ROLL_MS) as usize)
    }
}

/// Pitch or roll at `ms` milliseconds after the mode started, as `P-12` or `R 03`.
pub const fn angles(ms: u64, pitch_deg: f32, roll_deg: f32) -> Text {
    if (ms / ANGLE_MS).is_multiple_of(2) {
        angle(b'P', pitch_deg)
    } else {
        angle(b'R', roll_deg)
    }
}

/// A bubble that moves to the raised end, in half-digit steps of [`BUBBLE_STEP_DEG`].
///
/// `tilt_deg` is positive when the right end is up. Level shows ` OO `; past the reach, the
/// bubble stays on the end digit.
pub const fn bubble(tilt_deg: f32) -> Text {
    let position = clamp(round(tilt_deg / BUBBLE_STEP_DEG), BUBBLE_REACH) + BUBBLE_REACH;

    // Digit centres sit at even half-digit positions, so an odd position lights two digits.
    [
        cell(position, 0),
        cell(position, 2),
        cell(position, 4),
        cell(position, 6),
    ]
}

/// The bubble character if the bubble at `position` covers the digit centred at `centre`, both
/// in half digits.
const fn cell(position: i32, centre: i32) -> u8 {
    if (centre - position).abs() <= 1 {
        b'O'
    } else {
        b' '
    }
}

/// Four characters of `text`, from `start`.
const fn window(text: &[u8], start: usize) -> Text {
    [
        text[start],
        text[start + 1],
        text[start + 2],
        text[start + 3],
    ]
}

/// An angle as a label, a sign and two digits, such as `P-12`. Clamped to ±99.
const fn angle(label: u8, degrees: f32) -> Text {
    const NUMERALS: &[u8; 10] = b"0123456789";
    let value = clamp(round(degrees), 99);
    let sign = if value < 0 { b'-' } else { b' ' };
    let magnitude = value.unsigned_abs() as usize;

    [
        label,
        sign,
        NUMERALS[magnitude / 10],
        NUMERALS[magnitude % 10],
    ]
}

/// Rounds to the nearest integer, halves away from zero.
#[expect(
    clippy::cast_possible_truncation,
    reason = "callers pass angles, far inside the i32 range"
)]
const fn round(value: f32) -> i32 {
    (if value < 0.0 {
        value - 0.5
    } else {
        value + 0.5
    }) as i32
}

/// Limits `value` to `-limit..=limit`.
const fn clamp(value: i32, limit: i32) -> i32 {
    if value > limit {
        limit
    } else if value < -limit {
        -limit
    } else {
        value
    }
}

/// Compares two texts in a constant context.
const fn same(a: Text, b: Text) -> bool {
    a[0] == b[0] && a[1] == b[1] && a[2] == b[2] && a[3] == b[3]
}

const _: () = {
    assert!(same(intro(0), *b"RUST"));
    assert!(same(intro(1_000), *b"LOVE"));
    assert!(same(intro(2_000), *b"WOW!"));
    assert!(same(intro(3_000), *b"RUST"));
    assert!(same(intro(5_999), *b"WOW!"));
    assert!(same(intro(6_000), *b"    "));
    assert!(same(intro(6_000 + 4 * ROLL_MS), *b"RUST"));
    assert!(same(intro(6_000 + 14 * ROLL_MS), *b"WOW!"));
    assert!(same(intro(6_000 + 18 * ROLL_MS), *b"    "));
    assert!(same(intro(6_000 + 19 * ROLL_MS), *b"RUST"));

    assert!(same(angles(0, -12.4, 3.0), *b"P-12"));
    assert!(same(angles(ANGLE_MS, -12.4, 3.0), *b"R 03"));
    assert!(same(angles(0, -0.4, 0.0), *b"P 00"));
    assert!(same(angles(0, 120.0, 0.0), *b"P 99"));
    assert!(same(angles(0, -120.0, 0.0), *b"P-99"));

    assert!(same(bubble(0.2), *b" OO "));
    assert!(same(bubble(0.5), *b"  O "));
    assert!(same(bubble(1.0), *b"  OO"));
    assert!(same(bubble(9.0), *b"   O"));
    assert!(same(bubble(-0.5), *b" O  "));
    assert!(same(bubble(-9.0), *b"O   "));
};
