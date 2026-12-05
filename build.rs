//! Adds the esp-hal linker script.

/// Passes `linkall.x` to the linker.
fn main() {
    println!("cargo:rustc-link-arg=-Tlinkall.x");
}
