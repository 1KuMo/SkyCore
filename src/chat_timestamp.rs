//! SkySoft `ChatTimestamps`: locale `[HH:mm] ` or `[h:mm AM] ` prefix in dark
//! grey (0x555555), applied after compaction so equal messages still merge.
/// Formats from `com.skysoft.config.ChatTimestampFormat`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimestampFormat {
    TwentyFourHour,
    TwentyFourHourSeconds,
    TwelveHour,
    TwelveHourSeconds,
}

impl TimestampFormat {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "TWENTY_FOUR_HOUR" => Some(Self::TwentyFourHour),
            "TWENTY_FOUR_HOUR_SECONDS" => Some(Self::TwentyFourHourSeconds),
            "TWELVE_HOUR" => Some(Self::TwelveHour),
            "TWELVE_HOUR_SECONDS" => Some(Self::TwelveHourSeconds),
            _ => None,
        }
    }
}

/// Pure formatter used by tests; `hour` is local time 0..=23.
#[cfg(test)]
pub fn format_prefix(format: TimestampFormat, hour: u32, minute: u32, second: u32) -> String {
    format!("[{}] ", format_time(format, hour, minute, second))
}

fn format_time(format: TimestampFormat, hour: u32, minute: u32, second: u32) -> String {
    let (two_digit_hour, suffix) = match format {
        TimestampFormat::TwentyFourHour | TimestampFormat::TwentyFourHourSeconds => (hour, ""),
        TimestampFormat::TwelveHour | TimestampFormat::TwelveHourSeconds => {
            let display = match hour % 12 {
                0 => 12,
                other => other,
            };
            (display, if hour < 12 { " AM" } else { " PM" })
        }
    };
    let seconds = matches!(
        format,
        TimestampFormat::TwentyFourHourSeconds | TimestampFormat::TwelveHourSeconds
    );
    if seconds {
        format!("{two_digit_hour:02}:{minute:02}:{second:02}{suffix}")
    } else {
        format!("{two_digit_hour:02}:{minute:02}{suffix}")
    }
}

pub fn now_prefix(format: TimestampFormat) -> Option<String> {
    now_time(format).map(|time| format!("[{time}] "))
}

#[cfg(any(unix, windows))]
pub(super) fn now_time(format: TimestampFormat) -> Option<String> {
    // SAFETY: a null output pointer asks the C runtime to return the time only.
    let time = unsafe { libc::time(std::ptr::null_mut()) };
    if time == -1 {
        return None;
    }
    let tm = local_time(time)?;
    Some(format_time(
        format,
        tm.tm_hour as u32,
        tm.tm_min as u32,
        tm.tm_sec as u32,
    ))
}

#[cfg(any(unix, windows))]
fn local_time(time: libc::time_t) -> Option<libc::tm> {
    let mut tm = std::mem::MaybeUninit::uninit();
    // SAFETY: both calls take valid pointers and initialize the caller-owned
    // result on success. Never read it on failure.
    unsafe {
        #[cfg(unix)]
        let success = !libc::localtime_r(&time, tm.as_mut_ptr()).is_null();
        #[cfg(windows)]
        let success = libc::localtime_s(tm.as_mut_ptr(), &time) == 0;
        success.then(|| tm.assume_init())
    }
}

#[cfg(any(unix, windows))]
pub(super) fn profile_date(unix_ms: u64) -> Option<String> {
    let tm = local_time((unix_ms / 1_000).try_into().ok()?)?;
    Some(format!(
        "{:04}.{:02}.{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday
    ))
}

#[cfg(any(unix, windows))]
pub(super) fn scoreboard_date(unix_ms: u64) -> Option<String> {
    let tm = local_time((unix_ms / 1_000).try_into().ok()?)?;
    Some(format!(
        "{:02}/{:02}/{:04}",
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_year + 1900
    ))
}

#[cfg(not(any(unix, windows)))]
pub(super) fn scoreboard_date(_: u64) -> Option<String> {
    None
}

#[cfg(not(any(unix, windows)))]
pub(super) fn profile_date(_: u64) -> Option<String> {
    None
}

#[cfg(not(any(unix, windows)))]
pub(super) fn now_time(_: TimestampFormat) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(any(unix, windows))]
    #[test]
    fn converts_a_fixed_timestamp_to_local_clock_fields() {
        // Use a positive timestamp accepted by both runtimes. Only test
        // timezone-independent bounds: the builder can have any timezone.
        let tm = local_time(1_700_000_000).unwrap();
        assert!((0..24).contains(&tm.tm_hour));
        assert!((0..60).contains(&tm.tm_min));
        assert!((0..=60).contains(&tm.tm_sec));
    }

    #[test]
    fn formats_match_skysoft_chat_timestamp_formats() {
        assert_eq!(
            format_prefix(TimestampFormat::TwentyFourHour, 7, 5, 9),
            "[07:05] "
        );
        assert_eq!(
            format_prefix(TimestampFormat::TwentyFourHourSeconds, 23, 59, 8),
            "[23:59:08] "
        );
        assert_eq!(
            format_prefix(TimestampFormat::TwelveHour, 0, 5, 0),
            "[12:05 AM] "
        );
        assert_eq!(
            format_prefix(TimestampFormat::TwelveHourSeconds, 13, 7, 2),
            "[01:07:02 PM] "
        );
        assert_eq!(
            format_prefix(TimestampFormat::TwelveHour, 12, 0, 0),
            "[12:00 PM] "
        );
        assert_eq!(
            format_prefix(TimestampFormat::TwelveHour, 23, 59, 0),
            "[11:59 PM] "
        );
    }

    #[test]
    fn parses_imported_enum_names() {
        assert_eq!(
            TimestampFormat::parse("TWENTY_FOUR_HOUR"),
            Some(TimestampFormat::TwentyFourHour)
        );
        assert_eq!(
            TimestampFormat::parse("TWELVE_HOUR_SECONDS"),
            Some(TimestampFormat::TwelveHourSeconds)
        );
        assert_eq!(TimestampFormat::parse("invalid"), None);
    }
}
