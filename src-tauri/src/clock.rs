//! Wall-clock helper, kept dependency-free on purpose.

/// Seconds since the Unix epoch (0 if the system clock is before 1970).
pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
