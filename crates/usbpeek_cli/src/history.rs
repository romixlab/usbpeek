//! How busy each device was in the last minute, as a row of small bars.

use std::collections::{BTreeMap, VecDeque};
use usbpeek::types::Activity;

/// The bars of a device.
pub(crate) const BARS: usize = 15;

/// The measurements in a bar: with one each second, the bars are a minute.
const PER_BAR: usize = 4;

const SHAPES: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

/// How many in a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PerSecond(pub(crate) u64);

/// The highest rate in each bar, for each place, the newest last.
#[derive(Debug, Default)]
pub(crate) struct History {
    measured: usize,
    peaks: BTreeMap<String, VecDeque<PerSecond>>,
}

impl History {
    /// Takes in a measurement.
    pub(crate) fn add(&mut self, activity: &Activity) {
        if self.measured.is_multiple_of(PER_BAR) {
            for bars in self.peaks.values_mut() {
                bars.push_back(PerSecond(0));
                if bars.len() > BARS {
                    bars.pop_front();
                }
            }
        }
        self.measured += 1;
        for load in &activity.devices {
            let bars = self.peaks.entry(load.path.clone()).or_insert_with(|| VecDeque::from([PerSecond(0)]));
            if let Some(newest) = bars.back_mut() {
                *newest = per_second(load.transfers, activity).max(*newest);
            }
        }
        let is_here = |path: &String| activity.devices.iter().any(|load| load.path == *path);
        self.peaks.retain(|path, bars| is_here(path) || bars.iter().any(|peak| *peak > PerSecond(0)));
    }

    /// The bars of the device at `path` with the height of each, from 0 to 8. The newest is on the right.
    pub(crate) fn bars(&self, path: &str) -> [(char, usize); BARS] {
        let mut out = [(' ', 0); BARS];
        let peaks = self.peaks.get(path).into_iter().flatten().rev();
        for (bar, peak) in out.iter_mut().rev().zip(peaks) {
            let height = height(*peak);
            // a line along the bottom shows since when it is measured
            *bar = (SHAPES[height.max(1)], height);
        }
        out
    }
}

/// `count` in the time of `activity`, for one second.
pub(crate) fn per_second(count: u64, activity: &Activity) -> PerSecond {
    PerSecond(count.saturating_mul(1000) / activity.interval.0.max(1))
}

/// Each step is four times the rate of the one before, the same for all devices: a mouse and a disk both show.
fn height(rate: PerSecond) -> usize {
    let bits = usize::try_from(rate.0.bit_width()).unwrap_or_default();
    bits.div_ceil(2).min(SHAPES.len() - 1)
}

#[cfg(test)]
mod tests {
    use super::{BARS, History, PerSecond, height};
    use usbpeek::types::{Activity, Load, Milliseconds, UsbId};

    fn measure(history: &mut History, path: &str, transfers: u64) {
        let id = UsbId { vendor: 0x1209, product: 1 };
        let load = Load { path: path.to_owned(), id, name: String::new(), transfers, traffic: None };
        history.add(&Activity { time: String::new(), interval: Milliseconds(1000), devices: vec![load] });
    }

    fn text(history: &History, path: &str) -> String {
        history.bars(path).iter().map(|(shape, _)| shape).collect()
    }

    #[test]
    fn a_bar_holds_the_highest_of_four_measurements() {
        let mut history = History::default();
        for transfers in [0, 1000, 0, 0, 0, 1, 0, 0, 0] {
            measure(&mut history, "1-1", transfers);
        }
        assert_eq!(text(&history, "1-1").trim_start(), "▅▁▁");
        assert_eq!(history.bars("1-1")[BARS - 3..].iter().map(|b| b.1).collect::<Vec<_>>(), [5, 1, 0]);
        assert_eq!(text(&history, "1-2").trim(), "");
    }

    #[test]
    fn a_minute_later_it_is_forgotten() {
        let mut history = History::default();
        measure(&mut history, "1-1", 50);
        for _ in 0..4 * BARS {
            measure(&mut history, "1-2", 0);
        }
        assert_eq!(text(&history, "1-1").trim(), "");
        assert_eq!(text(&history, "1-2"), "▁".repeat(BARS));
    }

    #[test]
    fn heights_grow_with_the_rate() {
        assert_eq!([0, 1, 4, 100, 1000, 8000, 1_000_000].map(|rate| height(PerSecond(rate))), [0, 1, 2, 4, 5, 7, 8]);
    }
}
