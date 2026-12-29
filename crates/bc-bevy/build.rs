//! Injects the build timestamp constant displayed in the about dialog.
//!
//! The timestamp follows the locale-style form of the original web build:
//! local date and time as `YYYY/M/D HH:MM:SS`, not an ISO string. An explicit
//! `BC_BUILD_TIME` environment variable overrides the generated value.

use std::time::{SystemTime, UNIX_EPOCH};

/// One local calendar timestamp.
struct DateParts {
    year: i64,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

impl DateParts {
    /// Formats the timestamp as `YYYY/M/D HH:MM:SS`.
    fn format(&self) -> String {
        format!(
            "{}/{}/{} {:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

/// Reads the local time on Windows through the kernel API.
///
/// Safety: the call passes a valid pointer to a `SYSTEMTIME`-layout buffer.
#[cfg(windows)]
fn local_time() -> Option<DateParts> {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTime);
    }

    let mut time = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe { GetLocalTime(&mut time) };
    Some(DateParts {
        year: i64::from(time.year),
        month: u32::from(time.month),
        day: u32::from(time.day),
        hour: u32::from(time.hour),
        minute: u32::from(time.minute),
        second: u32::from(time.second),
    })
}

/// Reads the local time on Unix through the standard `date` command.
#[cfg(unix)]
fn local_time() -> Option<DateParts> {
    let output = std::process::Command::new("date")
        .args(["+%Y %m %d %H %M %S"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let mut parts = text.split_whitespace();
    let parse = |value: Option<&str>| -> Option<u32> { value?.parse().ok() };
    Some(DateParts {
        year: parts.next()?.parse().ok()?,
        month: parse(parts.next())?,
        day: parse(parts.next())?,
        hour: parse(parts.next())?,
        minute: parse(parts.next())?,
        second: parse(parts.next())?,
    })
}

/// Fallback local time for targets without a platform clock probe.
#[cfg(not(any(windows, unix)))]
fn local_time() -> Option<DateParts> {
    None
}

/// Converts days since the Unix epoch into a civil calendar date.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year + i64::from(month <= 2);
    (year, month as u32, day as u32)
}

/// UTC fallback when the platform clock probe is unavailable.
fn utc_time() -> Option<DateParts> {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    let seconds = elapsed.as_secs() as i64;
    let days = seconds.div_euclid(86_400);
    let of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    Some(DateParts {
        year,
        month,
        day,
        hour: (of_day / 3_600) as u32,
        minute: ((of_day % 3_600) / 60) as u32,
        second: (of_day % 60) as u32,
    })
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=BC_BUILD_TIME");
    let explicit = std::env::var("BC_BUILD_TIME").unwrap_or_default();
    let stamp = if !explicit.trim().is_empty() {
        explicit
    } else {
        local_time()
            .or_else(utc_time)
            .map(|parts| parts.format())
            .unwrap_or_else(|| String::from("unknown"))
    };
    println!("cargo:rustc-env=BC_BUILD_TIME={stamp}");
}
