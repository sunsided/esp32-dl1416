//! Tap detection on the edges of the board, from the accelerometer.

/// Smallest change of in-plane acceleration between two samples that counts as a tap, in g.
const TAP_JERK_G: f32 = 0.4;

/// Samples to ignore after a tap, so that the ringing does not count again: 0.5 s at 100 Hz.
const QUIET_SAMPLES: u8 = 50;

/// Finds taps on the edges of the board: sharp changes of acceleration in the board plane.
///
/// Taps on the face, and setting the board down, move it mostly along Z and do not count.
pub struct TapDetector {
    /// Acceleration of the previous sample in g, or `None` before the first one.
    previous: Option<[f32; 3]>,
    /// Samples left to ignore after the last tap.
    quiet: u8,
}

impl TapDetector {
    /// Creates a detector that waits for its first sample.
    pub const fn new() -> Self {
        Self {
            previous: None,
            quiet: 0,
        }
    }

    /// Takes the next acceleration sample, in g. Returns whether it ends a tap.
    pub fn update(&mut self, accel: [f32; 3]) -> bool {
        let Some(previous) = self.previous.replace(accel) else {
            return false;
        };

        if self.quiet > 0 {
            self.quiet -= 1;
            return false;
        }

        let tapped = is_tap([0, 1, 2].map(|axis| accel[axis] - previous[axis]));
        if tapped {
            self.quiet = QUIET_SAMPLES;
        }

        tapped
    }
}

/// Whether a change of acceleration between two samples, in g, is a tap on an edge.
const fn is_tap([x, y, z]: [f32; 3]) -> bool {
    let in_plane = x * x + y * y;

    in_plane >= TAP_JERK_G * TAP_JERK_G && in_plane > z * z
}

const _: () = {
    assert!(is_tap([0.4, 0.0, 0.1]));
    assert!(is_tap([0.0, -0.4, 0.1]));
    assert!(!is_tap([0.1, 0.1, 0.0]));
    assert!(!is_tap([0.3, 0.3, 0.8]));
};
