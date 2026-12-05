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

/// Time that the level bubble stays on, and then off, while it blinks, in milliseconds.
const BLINK_MS: u64 = 100;

/// Tilt past which the arrow of the level blinks too, in degrees: clearly past 45°.
const WAY_OUT_DEG: f32 = 50.0;

/// Words that the display shows at random while the board is upside down.
pub const PANIC_WORDS: [Text; 8] = [
    *b"WTF?", *b"HELP", *b"OOPS", *b"HUH?", *b"UHOH", *b"SOS!", *b"AAAH", *b"HEY!",
];

/// What the level shows past the left end of its reach. On this display `(` looks like `<`;
/// `<` itself has a bar under it.
const LEFT_OUT: Text = *b"(   ";

/// What the level shows past the right end of its reach, see [`LEFT_OUT`].
const RIGHT_OUT: Text = *b"   )";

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

/// A bubble that moves to the raised end, in half-digit steps of [`BUBBLE_STEP_DEG`], at `ms`
/// milliseconds after the mode started.
///
/// `tilt_deg` is positive when the right end is up. The bubble stays one digit wide: between
/// two digits it splits into `]` and `[`. Dead level, it blinks as ` ][ `. Past the reach, an
/// arrow on the end digit points to the raised end; past [`WAY_OUT_DEG`], the arrow blinks.
pub const fn bubble(ms: u64, tilt_deg: f32) -> Text {
    let steps = round(tilt_deg / BUBBLE_STEP_DEG);

    let blink_off = !(ms / BLINK_MS).is_multiple_of(2);

    if blink_off && (steps == 0 || tilt_deg.abs() >= WAY_OUT_DEG) {
        return *b"    ";
    }

    if steps > BUBBLE_REACH {
        return RIGHT_OUT;
    }

    if steps < -BUBBLE_REACH {
        return LEFT_OUT;
    }

    // Digit centres sit at even half-digit positions, so an odd position splits the bubble.
    let position = steps + BUBBLE_REACH;
    [
        cell(position, 0),
        cell(position, 2),
        cell(position, 4),
        cell(position, 6),
    ]
}

/// What the digit centred at `centre` shows of the bubble at `position`, both in half digits.
///
/// `O` when the bubble sits on the digit, `]` or `[` when it straddles the gap to the right
/// or to the left of the digit.
const fn cell(position: i32, centre: i32) -> u8 {
    match position - centre {
        0 => b'O',
        1 => b']',
        -1 => b'[',
        _ => b' ',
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

    assert!(same(bubble(0, 0.2), *b" ][ "));
    assert!(same(bubble(BLINK_MS, 0.2), *b"    "));
    assert!(same(bubble(2 * BLINK_MS, -0.2), *b" ][ "));
    assert!(same(bubble(BLINK_MS, 0.5), *b"  O "));
    assert!(same(bubble(0, 1.0), *b"  ]["));
    assert!(same(bubble(0, 1.5), *b"   O"));
    assert!(same(bubble(0, 1.8), *b"   )"));
    assert!(same(bubble(0, -0.5), *b" O  "));
    assert!(same(bubble(0, -1.0), *b"][  "));
    assert!(same(bubble(0, -1.5), *b"O   "));
    assert!(same(bubble(0, -9.0), *b"(   "));
    assert!(same(bubble(BLINK_MS, -9.0), *b"(   "));
    assert!(same(bubble(BLINK_MS, -49.0), *b"(   "));
    assert!(same(bubble(BLINK_MS, -50.0), *b"    "));
    assert!(same(bubble(BLINK_MS, 60.0), *b"    "));
    assert!(same(bubble(0, 60.0), *b"   )"));
    assert!(same(bubble(BLINK_MS, 1.8), *b"   )"));
};
