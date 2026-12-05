//! MPU-6050 test firmware for the ESP32-C3 `SuperMini` perfboard.
//!
//! Shows `RUST` and `LOVE` on the display, then brings up the MPU-6050 and logs its
//! readings over USB 10 times per second: acceleration, angular rate, temperature and tilt.
//!
//! See [`esp32_dl1416::imu`] for the wiring.

#![no_std]
#![no_main]
#![forbid(unsafe_code)]

use esp_backtrace as _;
use esp_hal::{delay::Delay, gpio::Input, main};
use esp_println::println;
use esp32_dl1416::display;
use esp32_dl1416::imu::{self, Imu};
use mpu6050::Sample;

esp_bootloader_esp_idf::esp_app_desc!();

/// Time that each word of the intro stays on the display, in milliseconds.
const INTRO_MS: u32 = 1_500;

/// Number of samples at rest that give the gyroscope bias: 5 s at 100 Hz.
const BIAS_SAMPLES: u16 = 500;

/// Number of samples per log line: 10 lines per second at 100 Hz.
const SAMPLES_PER_LINE: u32 = 10;

/// Waits for the next sample and reads it. Logs a missing pulse or a bus error.
fn next_sample(imu: &mut Imu<'_>, int: &Input<'_>) -> Option<Sample> {
    if !imu::wait_for_data(int) {
        println!("WARNING: no data-ready pulse on INT (GPIO3)");
    }

    match imu.read_sample() {
        Ok(sample) => Some(sample),
        Err(error) => {
            println!("ERROR: read failed: {error:?}");
            None
        }
    }
}

/// Averages the gyroscope over [`BIAS_SAMPLES`] samples, in °/s. The board must be still.
fn gyro_bias(imu: &mut Imu<'_>, int: &Input<'_>) -> [f32; 3] {
    println!("Gyroscope calibration: keep the board still for 5 s");
    let mut sum = [0.0_f32; 3];

    for _ in 0..BIAS_SAMPLES {
        if let Some(sample) = next_sample(imu, int) {
            for (total, value) in sum.iter_mut().zip(sample.gyro_dps) {
                *total += value;
            }
        }
    }

    let bias = sum.map(|total| total / f32::from(BIAS_SAMPLES));
    println!(
        "Gyroscope bias: {:+.3} {:+.3} {:+.3} deg/s",
        bias[0], bias[1], bias[2]
    );

    bias
}

/// Tilt from the accelerometer, in degrees: (pitch, roll). Valid at rest only.
fn tilt([x, y, z]: [f32; 3]) -> (f32, f32) {
    let pitch = libm::atan2f(-x, libm::sqrtf(y * y + z * z));
    let roll = libm::atan2f(y, z);

    (pitch.to_degrees(), roll.to_degrees())
}

/// Logs one sample, with the gyroscope bias removed.
fn log_sample(sample: &Sample, bias: [f32; 3]) {
    let [ax, ay, az] = sample.accel_g;
    let [gx, gy, gz] = [0, 1, 2].map(|axis| sample.gyro_dps[axis] - bias[axis]);
    let (pitch, roll) = tilt(sample.accel_g);

    println!(
        "accel {ax:+.3} {ay:+.3} {az:+.3} g | gyro {gx:+7.2} {gy:+7.2} {gz:+7.2} deg/s | \
         {:.1} C | pitch {pitch:+6.1} roll {roll:+6.1} deg",
        sample.temperature_celsius
    );
}

/// Shows the intro, brings up the MPU-6050, then logs its readings forever.
#[main]
fn main() -> ! {
    let p = esp_hal::init(esp_hal::Config::default());
    let delay = Delay::new();

    let mut display = display!(p);
    display.show(*b"RUST");
    delay.delay_millis(INTRO_MS);
    display.show(*b"LOVE");
    delay.delay_millis(INTRO_MS);

    let (mut imu, int) = match imu::connect(p.I2C0, p.GPIO2, p.GPIO1, p.GPIO3) {
        Ok(connection) => connection,
        Err(error) => {
            println!("ERROR: MPU-6050 bring-up failed: {error:?}");
            loop {
                delay.delay_millis(1_000);
            }
        }
    };

    println!("MPU-6050 ready: 100 Hz, 44 Hz filter, +-2 g, +-250 deg/s");
    let bias = gyro_bias(&mut imu, &int);

    let mut count: u32 = 0;

    loop {
        // Wraps after 497 days, which only shifts the log lines by a few samples.
        count = count.wrapping_add(1);

        if let Some(sample) = next_sample(&mut imu, &int)
            && count.is_multiple_of(SAMPLES_PER_LINE)
        {
            log_sample(&sample, bias);
        }
    }
}
