/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:15.986118
+ Revised: 	2026/11/29 20:09:38.949369
*/

//! When the daily check is due: 24 hours after the last successful check, 1 hour after a failed one.

/// Seconds after a successful check before the next one.
pub const AFTER_SUCCESS: u64 = 24 * 60 * 60;
/// Seconds after a failed check before trying again.
pub const AFTER_FAILURE: u64 = 60 * 60;

/// When checks last happened, in seconds since 1970.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Checked {
    /// The last check that got an answer.
    pub success: Option<u64>,
    /// The last check started, whatever its result.
    pub attempt: Option<u64>,
}

/// Whether a check is due at `now`. A time in the future (the clock was set back) waits at most one interval.
pub fn is_due(checked: Checked, now: u64) -> bool {
    let failed_last = match (checked.attempt, checked.success) {
        (Some(attempt), Some(success)) => attempt > success,
        (Some(_), None) => true,
        (None, _) => false,
    };
    let (last, interval) =
        if failed_last { (checked.attempt, AFTER_FAILURE) } else { (checked.success, AFTER_SUCCESS) };
    let Some(last) = last else { return true };
    now.saturating_sub(last) >= interval || last.saturating_sub(now) > interval
}

/// `text` as saved: `success = <seconds>` and `attempt = <seconds>` lines; anything unreadable counts as never.
pub fn parse(text: &str) -> Checked {
    let value = |key: &str| {
        text.lines().find_map(|line| line.strip_prefix(key)?.trim_start().strip_prefix('=')?.trim().parse().ok())
    };
    Checked { success: value("success"), attempt: value("attempt") }
}

/// `checked` as saved.
pub fn render(checked: Checked) -> String {
    let line = |key: &str, value: Option<u64>| value.map(|value| format!("{key} = {value}\n")).unwrap_or_default();
    format!("{}{}", line("success", checked.success), line("attempt", checked.attempt))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_000_000;

    fn checked(success: Option<u64>, attempt: Option<u64>) -> Checked {
        Checked { success, attempt }
    }

    #[test]
    fn never_checked_is_due() {
        assert!(is_due(Checked::default(), NOW));
    }

    #[test]
    fn a_success_waits_a_day() {
        assert!(!is_due(checked(Some(NOW - AFTER_SUCCESS + 1), Some(NOW - AFTER_SUCCESS + 1)), NOW));
        assert!(is_due(checked(Some(NOW - AFTER_SUCCESS), Some(NOW - AFTER_SUCCESS)), NOW));
    }

    #[test]
    fn a_failure_waits_an_hour() {
        let success = Some(NOW - 2 * AFTER_FAILURE);
        assert!(!is_due(checked(success, Some(NOW - AFTER_FAILURE + 1)), NOW));
        assert!(is_due(checked(success, Some(NOW - AFTER_FAILURE)), NOW));
        assert!(!is_due(checked(None, Some(NOW - 10)), NOW));
    }

    #[test]
    fn a_time_in_the_future_waits_at_most_one_interval() {
        assert!(!is_due(checked(Some(NOW + 60), Some(NOW + 60)), NOW));
        assert!(is_due(checked(Some(NOW + AFTER_SUCCESS + 1), Some(NOW + AFTER_SUCCESS + 1)), NOW));
    }

    #[test]
    fn the_saved_text_round_trips_and_bad_lines_count_as_never() {
        let both = checked(Some(5), Some(7));
        assert_eq!(parse(&render(both)), both);
        assert_eq!(render(Checked::default()), "");
        assert_eq!(parse("success = soon\nattempt=9\n"), checked(None, Some(9)));
    }
}
