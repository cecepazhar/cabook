//! When a check may be set (format document, section 8).

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use edition_format::Available;

/// `day` is the Gregorian date of the planner day, `now` is local time.
pub fn is_available(rule: Available, day: NaiveDate, now: NaiveDateTime) -> bool {
    match rule {
        Available::Anytime => true,
        Available::Day => now.date() >= day,
        Available::Eve => day
            .pred_opt()
            .zip(NaiveTime::from_hms_opt(18, 0, 0))
            .is_some_and(|(eve, six)| now >= eve.and_time(six)),
    }
}
