//! Any bytes decode: no panic, and every byte is in exactly one block.

use crate::classes::{AUDIO, AUDIO_2, HID, VIDEO};
use crate::known::{BOS, SERIAL};
use usbpeek_decode::{bos, container_ids, descriptors, fastest, report};
use usbpeek_types::{Block, Speed};

/// The blocks and their fields lie one after the other, from `at` on, without a gap.
fn walk(blocks: &[Block], mut at: usize) -> usize {
    for block in blocks {
        assert_eq!(block.offset, at, "{block:?}");
        let fields: usize = block.fields.iter().map(|f| f.length).sum();
        assert_eq!(fields, block.length, "{block:?}");
        at = walk(&block.children, at + block.length);
    }
    at
}

fn check(bytes: &[u8]) {
    for speed in [None, Some(Speed::Low), Some(Speed::Full), Some(Speed::High), Some(Speed::SuperPlus)] {
        assert_eq!(walk(&descriptors(bytes, speed), 0), bytes.len());
    }
    assert_eq!(walk(&bos(bytes), 0), bytes.len());
    assert_eq!(walk(&report(bytes), 0), bytes.len());
    fastest(bytes);
    for range in container_ids(bytes) {
        assert!(bytes.get(range).is_some());
    }
}

#[test]
fn every_cut_of_a_good_descriptor() {
    for good in [SERIAL, BOS, AUDIO, AUDIO_2, HID, VIDEO] {
        for end in 0..=good.len() {
            check(&good[..end]);
        }
    }
}

/// Every value at every place.
fn change_each_byte(good: &[u8]) {
    for at in 0..good.len() {
        for value in 0..=255 {
            let mut bytes = good.to_vec();
            bytes[at] = value;
            check(&bytes);
        }
    }
}

#[test]
fn every_byte_of_a_configuration_changed() {
    change_each_byte(SERIAL);
}

#[test]
fn every_byte_of_an_audio_function_changed() {
    change_each_byte(AUDIO);
}

#[test]
fn every_byte_of_an_audio_2_function_changed() {
    change_each_byte(AUDIO_2);
}

#[test]
fn every_byte_of_a_video_function_changed() {
    change_each_byte(VIDEO);
}

#[test]
fn every_byte_of_a_hid_interface_changed() {
    change_each_byte(HID);
}

#[test]
fn every_byte_of_an_object_store_changed() {
    change_each_byte(BOS);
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
