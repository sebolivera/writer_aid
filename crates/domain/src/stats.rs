//! Weekly writing summary, computed from every device's day counts.

use crate::device::{DeviceState, WeekSummary};
use crate::time::DayKey;

/// See [`crate::week_summary`].
pub(crate) fn week_summary(devices: &[DeviceState], today: DayKey) -> WeekSummary {
    let monday = today.week_start();
    let mut week = [0_u32; 7];
    for (offset, slot) in (0..=today.weekday()).zip(week.iter_mut()) {
        let day = monday.plus(i32::from(offset));
        *slot = devices
            .iter()
            .filter_map(|device| device.days.get(&day))
            .fold(0, |sum, words| sum.saturating_add(*words));
    }
    let written = week.iter().filter(|words| **words > 0).count();
    WeekSummary {
        words_today: week.get(usize::from(today.weekday())).copied().unwrap_or(0),
        days_written: u8::try_from(written).unwrap_or(u8::MAX),
        week,
    }
}

#[cfg(test)]
mod tests {
    use crate::device::{DeviceState, WeekSummary, week_summary};
    use crate::ids::DeviceId;
    use crate::time::DayKey;

    fn device(byte: u8, days: &[(i32, u32)]) -> DeviceState {
        DeviceState {
            device: DeviceId::from_bytes([byte; 16]),
            name: format!("Device {byte}"),
            days: days
                .iter()
                .map(|(day, words)| (DayKey::new(*day), *words))
                .collect(),
            bridge: None,
            last_open: None,
            extra: crate::Extra::new(),
        }
    }

    #[test]
    fn sums_devices_from_monday_to_today() {
        let wednesday = DayKey::new(-1);
        let desk = device(1, &[(-3, 100), (-1, 50), (-4, 999), (0, 7)]);
        let phone = device(2, &[(-3, 20), (-1, 5)]);
        let summary = week_summary(&[desk, phone], wednesday);
        let expected = WeekSummary {
            words_today: 55,
            days_written: 2,
            week: [120, 0, 55, 0, 0, 0, 0],
        };
        assert_eq!(summary, expected, "last week and tomorrow are ignored");
    }

    #[test]
    fn empty_week_is_zero() {
        let summary = week_summary(&[], DayKey::new(3));
        assert_eq!(summary, WeekSummary::default(), "nothing written");
    }
}
