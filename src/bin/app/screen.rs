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
const WORDS_ROLL: &[u8] = b"    RUST LOVE WOW!    ";

/// Hint that rolls through instead of [`WORDS_ROLL`] now and then. Padded to the same length,
/// so that each intro cycle takes the same time.
const TAP_ROLL: &[u8] = b"    TAP TO TOGGLE     ";

/// Every this many intro cycles, the last one rolls [`TAP_ROLL`].
const TAP_HINT_EVERY: u64 = 3;

/// Question that rolls through while nobody uses the board.
const STILL_THERE_ROLL: &[u8] = b"    STILL THERE?    ";

/// Plea that rolls through instead of [`STILL_THERE_ROLL`], at random.
const MISS_YOU_ROLL: &[u8] = b"    MISS YOU!    ";

/// Time between two idle rolls, in milliseconds.
const STILL_THERE_EVERY_MS: u64 = 30_000;

/// Frames of the eyes that replace the second round of words in some intro cycles, and how
/// long each stays, in milliseconds. Together they take as long as that round. The eyes open
/// again after the last blink and hold, as a pause before what follows.
const EYES: [(Text, u64); 7] = [
    (*b" O.O", 600),
    (*b" -.-", 150),
    (*b" O.O", 400),
    (*b"O.O ", 600),
    (*b" O.O", 400),
    (*b" -.-", 150),
    (*b" O.O", 700),
];

/// Frames of the welcome when someone picks up the board after it was idle, and how long each
/// stays, in milliseconds.
const WELCOME: [(Text, u64); 2] = [(*b" OH,", 600), (*b" HI!", 900)];

/// Time between two plays of [`EYES`] while the level sits still, in milliseconds.
const LEVEL_EYES_EVERY_MS: u64 = 10_000;

/// One in this many intro cycles shows [`EYES`], at random.
const EYES_ONE_IN: u64 = 2;

/// Time for each step of a roll, in milliseconds.
const ROLL_MS: u64 = 300;

/// Frames of the greeting at power-up and how long each stays, in milliseconds. A pair of eyes
/// looks around and blinks, then says hi. [`TAP_ROLL`] follows.
const GREETING: [(Text, u64); 7] = [
    (*b"O.O ", 700),
    (*b" O.O", 700),
    (*b" -.-", 150),
    (*b" O.O", 600),
    (*b"O.O ", 500),
    (*b"    ", 300),
    (*b" HI ", 1_200),
];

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

/// Intro at `ms` milliseconds after it started: the words in turn, then a roll, repeating.
///
/// Every [`TAP_HINT_EVERY`]th cycle rolls [`TAP_ROLL`] instead of [`WORDS_ROLL`]. About one in
/// [`EYES_ONE_IN`] cycles shows [`EYES`] instead of the second round of words; `seed` picks
/// which ones, so that each power-up differs.
pub const fn intro(ms: u64, seed: u64) -> Text {
    let words_ms = WORD_STEPS * WORD_MS;
    let cycle_ms = words_ms + roll_ms(WORDS_ROLL);
    let cycle = ms / cycle_ms;
    let t = ms % cycle_ms;

    if t >= words_ms / 2 && t < words_ms && shows_eyes(cycle, seed) {
        return or_blank(frames(&EYES, t - words_ms / 2));
    }

    if t < words_ms {
        return WORDS[(t / WORD_MS % WORDS.len() as u64) as usize];
    }

    let text = if shows_tap_hint(cycle) {
        TAP_ROLL
    } else {
        WORDS_ROLL
    };

    or_blank(roll(text, t - words_ms))
}

/// Greeting at `ms` milliseconds after power-up: [`GREETING`], then [`TAP_ROLL`]. `None` once
/// it is over.
pub const fn greeting(ms: u64) -> Option<Text> {
    match frames(&GREETING, ms) {
        Some(text) => Some(text),
        None => roll(TAP_ROLL, ms - duration(&GREETING)),
    }
}

/// Welcome at `ms` milliseconds after someone picked up the idle board. `None` once it is over.
pub const fn welcome(ms: u64) -> Option<Text> {
    frames(&WELCOME, ms)
}

/// Eyes of a level that sits still, at `ms` milliseconds after it went still: [`EYES`] every
/// [`LEVEL_EYES_EVERY_MS`]. `None` in between, for the bubble.
pub const fn level_eyes(ms: u64) -> Option<Text> {
    frames(&EYES, ms % LEVEL_EYES_EVERY_MS)
}

/// Idle message at `ms` milliseconds after the board went idle: every
/// [`STILL_THERE_EVERY_MS`], [`STILL_THERE_ROLL`] or [`MISS_YOU_ROLL`], as `seed` picks.
/// `None` between two rolls.
pub const fn still_there(ms: u64, seed: u64) -> Option<Text> {
    let text = if hash((ms / STILL_THERE_EVERY_MS) ^ seed).is_multiple_of(2) {
        STILL_THERE_ROLL
    } else {
        MISS_YOU_ROLL
    };

    roll(text, ms % STILL_THERE_EVERY_MS)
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

/// `text` rolling in from the right at `ms` milliseconds after it started, one character per
/// [`ROLL_MS`]. `None` once it is over.
const fn roll(text: &[u8], ms: u64) -> Option<Text> {
    let step = ms / ROLL_MS;

    if step < roll_steps(text) {
        Some(window(text, step as usize))
    } else {
        None
    }
}

/// The frame of an animation at `ms` milliseconds after it started. `None` once it is over.
const fn frames(animation: &[(Text, u64)], ms: u64) -> Option<Text> {
    let mut start = 0;
    let mut frame = 0;

    while frame < animation.len() {
        let (text, length) = animation[frame];

        if ms < start + length {
            return Some(text);
        }

        start += length;
        frame += 1;
    }

    None
}

/// Total time of an animation, in milliseconds.
const fn duration(animation: &[(Text, u64)]) -> u64 {
    let mut total = 0;
    let mut frame = 0;

    while frame < animation.len() {
        total += animation[frame].1;
        frame += 1;
    }

    total
}

/// The text, or a blank display for `None`.
const fn or_blank(text: Option<Text>) -> Text {
    match text {
        Some(text) => text,
        None => *b"    ",
    }
}

/// Number of steps that `text` takes to roll through.
const fn roll_steps(text: &[u8]) -> u64 {
    (text.len() - DIGITS + 1) as u64
}

/// Time that `text` takes to roll through, in milliseconds.
const fn roll_ms(text: &[u8]) -> u64 {
    roll_steps(text) * ROLL_MS
}

/// Whether intro cycle number `cycle` rolls [`TAP_ROLL`]: the last of every
/// [`TAP_HINT_EVERY`]. Never the first cycle, since the greeting just rolled the hint.
const fn shows_tap_hint(cycle: u64) -> bool {
    cycle % TAP_HINT_EVERY == TAP_HINT_EVERY - 1
}

/// Whether intro cycle number `cycle` shows [`EYES`]: about one in [`EYES_ONE_IN`], as `seed`
/// picks. Never the first cycle, since the greeting just showed the eyes.
const fn shows_eyes(cycle: u64, seed: u64) -> bool {
    cycle > 0 && hash(cycle ^ seed).is_multiple_of(EYES_ONE_IN)
}

/// Scatters consecutive numbers, for picks that look random.
const fn hash(value: u64) -> u64 {
    // Fibonacci hashing; the top bits are the best mixed.
    value.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32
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

/// Frame `ms` milliseconds into the roll of the first intro cycle that shows [`TAP_ROLL`]. Panics, at compile time, if none of the first 10 cycles does.
const fn tap_cycle_frame(ms: u64) -> Text {
    let cycle_ms = WORD_STEPS * WORD_MS + roll_ms(WORDS_ROLL);
    let mut cycle = 0;

    while !shows_tap_hint(cycle) {
        cycle += 1;
        assert!(cycle < 10, "no tap hint in the first 10 cycles");
    }

    intro(cycle * cycle_ms + WORD_STEPS * WORD_MS + ms, 0)
}

/// Frame `ms` milliseconds into the eyes of the first intro cycle that shows [`EYES`], with
/// seed 0. Panics, at compile time, if none of the first 10 cycles does.
const fn eyes_cycle_frame(ms: u64) -> Text {
    let cycle_ms = WORD_STEPS * WORD_MS + roll_ms(WORDS_ROLL);
    let mut cycle = 0;

    while !shows_eyes(cycle, 0) {
        cycle += 1;
        assert!(cycle < 10, "no eyes in the first 10 cycles");
    }

    intro(cycle * cycle_ms + WORD_STEPS * WORD_MS / 2 + ms, 0)
}

/// Whether the first 8 idle rolls with seed 0 include both [`STILL_THERE_ROLL`] and
/// [`MISS_YOU_ROLL`], told apart by their 5th frame.
const fn both_idle_messages() -> bool {
    let (mut still, mut miss) = (false, false);
    let mut n = 0;

    while n < 8 {
        let frame = unwrap(still_there(n * STILL_THERE_EVERY_MS + 4 * ROLL_MS, 0));
        still |= same(frame, *b"STIL");
        miss |= same(frame, *b"MISS");
        n += 1;
    }

    still && miss
}

/// The text inside `text`, in a constant context. Panics, at compile time, on `None`.
const fn unwrap(text: Option<Text>) -> Text {
    match text {
        Some(text) => text,
        None => panic!("no text"),
    }
}

/// Compares two texts in a constant context.
const fn same(a: Text, b: Text) -> bool {
    a[0] == b[0] && a[1] == b[1] && a[2] == b[2] && a[3] == b[3]
}

const _: () = {
    assert!(WORDS_ROLL.len() == TAP_ROLL.len());
    assert!(!shows_tap_hint(0));
    assert!(!shows_tap_hint(1));
    assert!(shows_tap_hint(2));
    assert!(!shows_tap_hint(3));
    assert!(shows_tap_hint(5));
    assert!(duration(&EYES) == WORD_STEPS * WORD_MS / 2);
    assert!(!shows_eyes(0, 0));
    assert!(same(eyes_cycle_frame(0), *b" O.O"));
    assert!(same(eyes_cycle_frame(650), *b" -.-"));
    assert!(same(eyes_cycle_frame(2_200), *b" -.-"));
    assert!(same(eyes_cycle_frame(2_999), *b" O.O"));
    assert!(same(unwrap(welcome(0)), *b" OH,"));
    assert!(same(unwrap(welcome(600)), *b" HI!"));
    assert!(welcome(1_500).is_none());
    assert!(same(unwrap(level_eyes(0)), *b" O.O"));
    assert!(same(unwrap(level_eyes(650)), *b" -.-"));
    assert!(level_eyes(3_000).is_none());
    assert!(same(unwrap(level_eyes(LEVEL_EYES_EVERY_MS)), *b" O.O"));
    assert!(same(intro(0, 0), *b"RUST"));
    assert!(same(intro(1_000, 0), *b"LOVE"));
    assert!(same(intro(2_000, 0), *b"WOW!"));
    assert!(same(intro(3_000, 0), *b"RUST"));
    assert!(same(intro(5_999, 0), *b"WOW!"));
    assert!(same(intro(6_000, 0), *b"    "));
    assert!(same(intro(6_000 + 4 * ROLL_MS, 0), *b"RUST"));
    assert!(same(intro(6_000 + 14 * ROLL_MS, 0), *b"WOW!"));
    assert!(same(intro(6_000 + 18 * ROLL_MS, 0), *b"    "));
    assert!(same(intro(6_000 + 19 * ROLL_MS, 0), *b"RUST"));

    assert!(same(tap_cycle_frame(4 * ROLL_MS), *b"TAP "));
    assert!(same(tap_cycle_frame(13 * ROLL_MS), *b"GGLE"));

    assert!(same(unwrap(greeting(0)), *b"O.O "));
    assert!(same(unwrap(greeting(2_200)), *b"O.O "));
    assert!(same(unwrap(greeting(3_000)), *b" HI "));
    assert!(same(unwrap(greeting(4_150 + 4 * ROLL_MS)), *b"TAP "));
    assert!(greeting(4_150 + 19 * ROLL_MS).is_none());

    assert!(hash(0).is_multiple_of(2));
    assert!(same(unwrap(still_there(4 * ROLL_MS, 0)), *b"STIL"));
    assert!(still_there(17 * ROLL_MS, 0).is_none());
    assert!(same(unwrap(still_there(STILL_THERE_EVERY_MS, 0)), *b"    "));
    assert!(both_idle_messages());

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
