//! Any bytes decode: no panic, and every byte is in exactly one block. Run it with `just fuzz`.
//!
//! An input that fails goes into `fuzz/seeds`, where an ordinary test replays it from then on.
#![no_main]

libfuzzer_sys::fuzz_target!(|bytes: &[u8]| usbpeek_testkit::check_decoding(bytes));
