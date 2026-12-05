//! MPU-6050 on the I²C bus of the perfboard.
//!
//! | MPU-6050 | ESP32-C3 |
//! |----------|----------|
//! | SCL      | GPIO1    |
//! | SDA      | GPIO2    |
//! | INT      | GPIO3    |
//!
//! The module has 1 kΩ pull-ups on SDA and SCL, so the internal pull-ups stay off. It pulls
//! AD0 high, so the device answers at 0x69.

use esp_hal::{
    Blocking,
    delay::Delay,
    gpio::{
        DriveMode, Flex, Input, InputConfig, OutputConfig, Pin, interconnect::PeripheralOutput,
    },
    i2c::master::{self, I2c},
    peripherals::{GPIO1, GPIO2, GPIO3, I2C0},
    time::{Duration, Instant, Rate},
};
use mpu6050::{I2cInterface, Mpu6050, registers::ALTERNATIVE_DEVICE_ADDRESS};

/// Longest wait for a data-ready pulse. At 100 Hz, a pulse comes every 10 ms.
const DATA_TIMEOUT: Duration = Duration::from_millis(50);

/// Half a clock period of the bus recovery, in microseconds: 100 kHz.
const BIT_US: u32 = 5;

/// The driver on the I²C bus of the perfboard.
pub type Imu<'d> = Mpu6050<I2cInterface<I2c<'d, Blocking>>>;

/// Error of the MPU-6050 bring-up.
pub type Error = mpu6050::Error<master::Error>;

/// Frees the bus and brings up the MPU-6050 at 100 Hz, ±2 g and ±250 °/s, with a 44 Hz filter.
///
/// Returns the driver and the data-ready input `INT`, which pulses high for each new sample.
///
/// # Errors
///
/// Returns the bus error, or the identity mismatch, of the first failed register access.
///
/// # Panics
///
/// Never: the bus frequency is fixed at a valid 100 kHz.
pub fn connect<'d>(
    i2c: I2C0<'d>,
    sda: GPIO2<'d>,
    scl: GPIO1<'d>,
    int: GPIO3<'d>,
) -> Result<(Imu<'d>, Input<'d>), Error> {
    let config = master::Config::default().with_frequency(Rate::from_khz(100));
    let mut sda = i2c_line(sda);
    let mut scl = i2c_line(scl);
    recover_bus(&mut sda, &mut scl);

    let i2c = I2c::new(i2c, config)
        .expect("100 kHz is a valid I2C frequency")
        .with_sda(sda)
        .with_scl(scl);
    let mut imu = Mpu6050::new(i2c, ALTERNATIVE_DEVICE_ADDRESS);
    imu.init(&mpu6050::Config::default(), &mut Delay::new())?;

    Ok((imu, Input::new(int, InputConfig::default())))
}

/// Waits for a rising edge on `INT`. Returns `false` after [`DATA_TIMEOUT`].
///
/// The pulse is 50 µs long, so this polls without pause.
#[must_use]
pub fn wait_for_data(int: &Input<'_>) -> bool {
    let start = Instant::now();

    while int.is_high() {
        if start.elapsed() > DATA_TIMEOUT {
            return false;
        }
    }

    while int.is_low() {
        if start.elapsed() > DATA_TIMEOUT {
            return false;
        }
    }

    true
}

/// Makes a pin an open-drain I²C line without pull, released high.
///
/// The I²C driver would otherwise turn on the internal pull-up.
fn i2c_line<'d>(pin: impl PeripheralOutput<'d> + Pin + 'd) -> Flex<'d> {
    let mut line = Flex::new(pin);

    // High before the output turns on: a short low pulse could look like a START condition.
    line.set_high();
    line.apply_output_config(&OutputConfig::default().with_drive_mode(DriveMode::OpenDrain));
    line.set_input_enable(true);
    line.set_output_enable(true);

    line
}

/// Frees the bus if a device holds SDA low, then sends a STOP condition.
///
/// A reset of the ESP32 in the middle of a read leaves the MPU-6050 waiting for clocks, with
/// SDA low. Up to 9 clocks let it send the rest of its byte, as the I²C specification describes.
fn recover_bus(sda: &mut Flex<'_>, scl: &mut Flex<'_>) {
    let delay = Delay::new();

    for _ in 0..9 {
        if sda.is_high() {
            break;
        }

        scl.set_low();
        delay.delay_micros(BIT_US);
        scl.set_high();
        delay.delay_micros(BIT_US);
    }

    scl.set_low();
    sda.set_low();
    delay.delay_micros(BIT_US);
    scl.set_high();
    delay.delay_micros(BIT_US);
    sda.set_high();
    delay.delay_micros(BIT_US);
}
