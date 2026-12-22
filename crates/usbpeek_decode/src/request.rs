//! What a control request asks, from its setup packet.

use crate::layout::type_name;

/// The requests of the USB standard (USB 3.2, table 9-5).
const STANDARD: &[(u8, &str)] = &[
    (0, "GET_STATUS"),
    (1, "CLEAR_FEATURE"),
    (3, "SET_FEATURE"),
    (5, "SET_ADDRESS"),
    (6, "GET_DESCRIPTOR"),
    (7, "SET_DESCRIPTOR"),
    (8, "GET_CONFIGURATION"),
    (9, "SET_CONFIGURATION"),
    (10, "GET_INTERFACE"),
    (11, "SET_INTERFACE"),
    (12, "SYNCH_FRAME"),
    (48, "SET_SEL"),
    (49, "SET_ISOCH_DELAY"),
];

/// The request in words; none when `setup` is not the 8 bytes of a setup packet.
pub fn request_text(setup: &[u8]) -> Option<String> {
    let [kind, request, index_low, value_high, ..] = *setup else { return None };
    let word = |at: usize| Some(u16::from_le_bytes([*setup.get(at)?, *setup.get(at + 1)?]));
    let (value, index, length) = (word(2)?, word(4)?, word(6)?);
    let to = ["the device", "interface", "endpoint", "port"].get(usize::from(kind & 31)).copied().unwrap_or("?");
    let to = if kind.is_multiple_of(32) { String::new() } else { format!(" of {to} {}", index & 0xff) };
    let standard = STANDARD.iter().find(|(code, _)| *code == request).filter(|_| kind & 0x60 == 0);
    Some(match standard {
        Some((6, name)) => format!("{name} {} {index_low}{to}, up to {length} bytes", type_name(value_high)),
        Some((_, name)) => format!("{name} {value}{to}"),
        None => {
            let owner = ["standard", "class", "vendor", "reserved"][usize::from(kind >> 5 & 3)];
            format!("{owner} request 0x{request:02x}{to}, value 0x{value:04x}, index 0x{index:04x}, {length} bytes")
        }
    })
}

#[cfg(test)]
mod tests {
    use super::request_text;

    #[test]
    fn requests_in_words() {
        let text = |setup: [u8; 8]| request_text(&setup).expect("a setup packet");
        assert_eq!(text([0x80, 6, 0, 1, 0, 0, 18, 0]), "GET_DESCRIPTOR Device 0, up to 18 bytes");
        assert_eq!(text([0, 9, 1, 0, 0, 0, 0, 0]), "SET_CONFIGURATION 1");
        assert_eq!(text([2, 1, 0, 0, 0x81, 0, 0, 0]), "CLEAR_FEATURE 0 of endpoint 129");
        let class = "class request 0x20 of interface 1, value 0x0000, index 0x0001, 7 bytes";
        assert_eq!(text([0x21, 0x20, 0, 0, 1, 0, 7, 0]), class);
        assert_eq!(request_text(&[0x80, 6, 0, 1]), None);
    }
}
