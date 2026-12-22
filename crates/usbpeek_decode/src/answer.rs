//! What a device answers when it is asked: strings, port status, the `WebUSB` address.

/// The text of a string descriptor; none when it is not one.
pub fn string(bytes: &[u8]) -> Option<String> {
    let units: Vec<_> = body(bytes, 3)?.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
    Some(String::from_utf16_lossy(&units).trim_end_matches('\0').to_owned())
}

/// The languages in string descriptor 0.
pub fn languages(bytes: &[u8]) -> Vec<u16> {
    let pairs = body(bytes, 3).unwrap_or_default().as_chunks::<2>().0;
    pairs.iter().map(|b| u16::from_le_bytes(*b)).collect()
}

/// The address in a `WebUSB` URL descriptor.
pub fn web_usb_url(bytes: &[u8]) -> Option<String> {
    let (scheme, address) = body(bytes, 3)?.split_first()?;
    let scheme = match scheme {
        0 => "http://",
        1 => "https://",
        _ => "",
    };
    Some(format!("{scheme}{}", String::from_utf8_lossy(address)))
}

/// What follows the length and the type of a descriptor of this `kind`.
fn body(bytes: &[u8], kind: u8) -> Option<&[u8]> {
    let length = usize::from(*bytes.first()?);
    (bytes.get(1) == Some(&kind)).then(|| bytes.get(2..length.min(bytes.len()))).flatten()
}

/// The status word and the change word of a hub's port, in words.
pub fn port_status(status: u16, change: u16, is_super_speed: bool) -> (Vec<String>, Vec<String>) {
    let set = |word: u16, names: &[(u32, &str)]| -> Vec<String> {
        names.iter().filter(|(bit, _)| word >> bit & 1 == 1).map(|(_, name)| (*name).to_owned()).collect()
    };
    if !is_super_speed {
        let mut words = set(status, STATUS_2);
        // full speed has no bit of its own
        if status & 1 == 1 && status & 0x600 == 0 {
            words.push("full speed".to_owned());
        }
        return (words, set(change, CHANGE_2));
    }
    let mut words = set(status, STATUS_3);
    let link = LINK_STATES.get(usize::from(status >> 5 & 15)).copied().unwrap_or("unknown");
    words.push(format!("link {link}"));
    (words, set(change, CHANGE_3))
}

/// USB 2.0, tables 11-21 and 11-22.
const STATUS_2: &[(u32, &str)] = &[
    (0, "connected"),
    (1, "enabled"),
    (2, "suspended"),
    (3, "too much current"),
    (4, "in reset"),
    (8, "powered"),
    (9, "low speed"),
    (10, "high speed"),
    (11, "test mode"),
    (12, "indicator set by software"),
];
const CHANGE_2: &[(u32, &str)] =
    &[(0, "connection"), (1, "disabled by an error"), (2, "resumed"), (3, "current"), (4, "reset done")];

/// USB 3.2, tables 10-13 and 10-14.
const STATUS_3: &[(u32, &str)] =
    &[(0, "connected"), (1, "enabled"), (3, "too much current"), (4, "in reset"), (9, "powered")];
const CHANGE_3: &[(u32, &str)] = &[
    (0, "connection"),
    (3, "current"),
    (4, "reset done"),
    (5, "warm reset done"),
    (6, "link state"),
    (7, "link configuration failed"),
];
const LINK_STATES: &[&str] = &[
    "U0 (active)",
    "U1 (light sleep)",
    "U2 (sleep)",
    "U3 (suspended)",
    "disabled",
    "waiting for a device",
    "inactive after an error",
    "polling",
    "recovery",
    "hot reset",
    "compliance test",
    "loopback",
];
