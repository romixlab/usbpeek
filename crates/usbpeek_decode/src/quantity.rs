//! Numbers with a unit: times, sizes, rates and currents.

use std::time::Duration;
use usbpeek_types::{Bytes, Microseconds};

/// A field whose value counts something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Quantity {
    /// Bytes.
    Size,
    /// Bits.
    Bits,
    /// Bits per second.
    BitRate,
    /// A frequency.
    Hertz,
    /// Nanoseconds.
    Nanos,
    /// Microseconds.
    Micros,
    /// Milliseconds.
    Millis,
    /// Frames of 1 ms.
    Frames,
    /// Steps of 0.1 us: how long a USB 3 hub needs for a packet header.
    HeaderLatency,
    /// Steps of 2 ms: how long the power of a hub's port needs to become good.
    PowerGood,
    /// Milliamperes.
    Milliamps,
    /// Steps of 4 mA.
    FourMilliamps,
    /// Packets in a burst, less one.
    Burst,
    /// 2 to this power, in ms.
    Refresh,
}

impl Quantity {
    /// The words for a field that holds `value`.
    // spirit-level: allow(C0033) `self` is the unit: the value is what the field holds
    pub(crate) fn text(self, value: u64) -> String {
        match self {
            Self::Size => bytes(value),
            Self::Bits => format!("{value} {}", plural(value, "bit")),
            Self::BitRate => scaled(value.into(), ["bit/s", "kbit/s", "Mbit/s", "Gbit/s"]),
            Self::Hertz => scaled(value.into(), ["Hz", "kHz", "MHz", "GHz"]),
            Self::Nanos => time(Duration::from_nanos(value)),
            Self::Micros => time(Duration::from_micros(value)),
            Self::Millis | Self::Frames => time(Duration::from_millis(value)),
            Self::HeaderLatency => time(Duration::from_nanos(value * 100)),
            Self::PowerGood => time(Duration::from_millis(value * 2)),
            Self::Milliamps => format!("{value} mA"),
            Self::FourMilliamps => format!("{} mA", value * 4),
            Self::Burst => format!("up to {} {} in a burst", value + 1, plural(value + 1, "packet")),
            Self::Refresh => time(Duration::from_millis(1 << value.min(16))),
        }
    }
}

pub(crate) fn bytes(count: u64) -> String {
    format!("{count} {}", plural(count, "byte"))
}

fn plural(count: u64, one: &str) -> String {
    if count == 1 { one.to_owned() } else { format!("{one}s") }
}

/// A time in the unit that suits it.
pub(crate) fn time(time: Duration) -> String {
    scaled(time.as_nanos(), ["ns", "us", "ms", "s"])
}

/// How many bytes a second it makes, when `payload` bytes can go in every `interval`.
pub(crate) fn throughput(payload: u64, interval: Duration) -> Option<String> {
    Some(scaled((u128::from(payload) * 1_000_000_000).checked_div(interval.as_nanos())?, RATES))
}

const RATES: [&str; 4] = ["B/s", "kB/s", "MB/s", "GB/s"];

/// A time in the unit that suits it: `128 ms`.
pub fn time_text(took: Microseconds) -> String {
    time(Duration::from_micros(took.0))
}

/// The bytes of one second in the unit that suits them: `1.5 MB/s`.
pub fn rate_text(in_a_second: Bytes) -> String {
    scaled(in_a_second.0.into(), RATES)
}

/// The value in the largest unit that leaves at least 1, with at most three digits after the point.
///
/// Each unit is 1000 of the one before.
fn scaled(value: u128, units: [&str; 4]) -> String {
    let mut step = 1;
    let mut unit = units[0];
    for larger in &units[1..] {
        if value / step >= 1000 {
            step *= 1000;
            unit = larger;
        }
    }
    let thousandths = (value % step) * 1000 / step;
    let digits = format!("{}.{thousandths:03}", value / step);
    format!("{} {unit}", digits.trim_end_matches('0').trim_end_matches('.'))
}

#[cfg(test)]
mod tests {
    use super::{Bytes, Duration, Microseconds, Quantity, rate_text, scaled, throughput, time, time_text};

    #[test]
    fn units_follow_the_size() {
        let texts = [0, 1, 999, 1000, 1500, 125_000, 44_100_000, 32_768_000_000].map(|n| time(Duration::from_nanos(n)));
        assert_eq!(texts, ["0 ns", "1 ns", "999 ns", "1 us", "1.5 us", "125 us", "44.1 ms", "32.768 s"]);
        assert_eq!(scaled(u64::MAX.into(), ["a", "b", "c", "d"]), "18446744073.709 d");
    }

    #[test]
    fn steps_are_counted_in() {
        assert_eq!(Quantity::PowerGood.text(50), "100 ms");
        assert_eq!(Quantity::HeaderLatency.text(4), "400 ns");
        assert_eq!(Quantity::Burst.text(0), "up to 1 packet in a burst");
        assert_eq!(Quantity::Refresh.text(255), "65.536 s");
        assert_eq!(throughput(3 * 1024, Duration::from_micros(125)).as_deref(), Some("24.576 MB/s"));
        assert_eq!(throughput(1, Duration::ZERO), None);
        assert_eq!(rate_text(Bytes(1500)), "1.5 kB/s");
        assert_eq!(time_text(Microseconds(128_000)), "128 ms");
    }
}
