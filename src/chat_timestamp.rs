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
pub fn format_prefix(format: TimestampFormat, hour: u32, minute: u32, second: u32) -> String {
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
        format!("[{two_digit_hour:02}:{minute:02}:{second:02}{suffix}] ")
    } else {
        format!("[{two_digit_hour:02}:{minute:02}{suffix}] ")
    }
}

pub fn now_prefix(format: TimestampFormat) -> Option<String> {
    // SAFETY: localtime_r writes into the valid, zero-initialised `tm` and
    // `time` writes into a valid `time_t`; the returned pointer is only
    // checked and never retained.
    let (hour, minute, second) = unsafe {
        let mut time: libc::time_t = 0;
        if libc::time(&mut time) == -1 {
            return None;
        }
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&time, &mut tm).is_null() {
            return None;
        }
        (tm.tm_hour as u32, tm.tm_min as u32, tm.tm_sec as u32)
    };
    Some(format_prefix(format, hour, minute, second))
}

#[cfg(test)]
mod tests {
    use super::*;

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
