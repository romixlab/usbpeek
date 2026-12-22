//! Any bytes decode: no panic, and every byte is in exactly one block.
//!
//! The bytes begin as the seeds of the fuzz target: good descriptors, and inputs that failed once.

use std::path::Path;
use usbpeek_testkit::check_decoding as check;

fn seed(name: &str) -> Vec<u8> {
    std::fs::read(seeds().join(name)).expect("a seed")
}

fn seeds() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../fuzz/seeds"))
}

#[test]
fn every_cut_of_every_seed() {
    let entries: Vec<_> = std::fs::read_dir(seeds()).expect("the seeds").flatten().collect();
    assert!(entries.len() >= 7);
    for entry in entries {
        let bytes = std::fs::read(entry.path()).expect("a seed");
        for end in 0..=bytes.len() {
            check(&bytes[..end]);
        }
    }
}

/// Every value at every place.
fn change_each_byte(name: &str) {
    let good = seed(name);
    for at in 0..good.len() {
        for value in 0..=255 {
            let mut bytes = good.clone();
            bytes[at] = value;
            check(&bytes);
        }
    }
}

#[test]
fn every_byte_of_a_configuration_changed() {
    change_each_byte("serial");
}

#[test]
fn every_byte_of_an_audio_function_changed() {
    change_each_byte("audio");
}

#[test]
fn every_byte_of_an_audio_2_function_changed() {
    change_each_byte("audio_2");
}

#[test]
fn every_byte_of_a_video_function_changed() {
    change_each_byte("video");
}

#[test]
fn every_byte_of_a_hid_interface_changed() {
    change_each_byte("hid");
}

#[test]
fn every_byte_of_a_report_descriptor_changed() {
    change_each_byte("mouse");
}

#[test]
fn every_byte_of_an_object_store_changed() {
    change_each_byte("bos");
}

#[test]
fn every_byte_of_a_microsoft_set_changed() {
    change_each_byte("microsoft");
}

#[test]
fn noise() {
    // xorshift with a fixed seed: the same noise on every run
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..20_000 {
        let length = next() % 80;
        // small numbers are likely lengths and types, so half of the bytes are small
        let byte = |n: u64| (if n & 0x100 == 0 { n % 20 } else { n & 0xff }) as u8;
        check(&(0..length).map(|_| byte(next())).collect::<Vec<_>>());
    }
}
