//! Generates Kotlin and Swift bindings: `cargo run -p cdrp-ffi --features cli --bin uniffi-bindgen`.
fn main() {
    uniffi::uniffi_bindgen_main();
}
