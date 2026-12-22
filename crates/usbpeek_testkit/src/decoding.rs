//! What holds for the decoding of any bytes, for the tests and the fuzz target.

use usbpeek_decode::{bos, container_ids, descriptors, fastest, languages, microsoft_os, report, string, web_usb_url};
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

/// Decodes any bytes in every way there is.
///
/// # Panics
///
/// When a byte is in no block or in two, or when the decoder itself panics.
pub fn check_decoding(bytes: &[u8]) {
    for speed in [None, Some(Speed::Low), Some(Speed::Full), Some(Speed::High), Some(Speed::SuperPlus)] {
        assert_eq!(walk(&descriptors(bytes, speed), 0), bytes.len());
    }
    assert_eq!(walk(&bos(bytes), 0), bytes.len());
    assert_eq!(walk(&report(bytes), 0), bytes.len());
    assert_eq!(walk(&microsoft_os(bytes), 0), bytes.len());
    fastest(bytes);
    string(bytes);
    languages(bytes);
    web_usb_url(bytes);
    for range in container_ids(bytes) {
        assert!(bytes.get(range).is_some());
    }
}
