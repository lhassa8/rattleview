//! A date picker's day, as the kit counts days: from 1 January 1970, where the user is.

use objc2::rc::Retained;
use objc2_foundation::NSDate;

/// The last day that a picker goes to: 31 December 9999.
pub(crate) const LAST: u32 = 2_932_896;

/// How many seconds the user's clock is ahead of Greenwich's at a moment. It changes with summer time.
fn ahead(seconds: i64) -> i64 {
    // SAFETY: each fills in what it's given.
    let is = unsafe {
        let mut is = std::mem::zeroed::<libc::tm>();
        libc::tzset();
        libc::localtime_r(&(seconds as libc::time_t), &mut is);
        is
    };
    is.tm_gmtoff as i64
}

/// Noon of a day, where the user is: no change of the clocks moves that into another day.
pub(crate) fn noon(day: u32) -> Retained<NSDate> {
    let at_greenwich = i64::from(day.min(LAST)) * 86_400 + 43_200;
    NSDate::dateWithTimeIntervalSince1970((at_greenwich - ahead(at_greenwich)) as f64)
}

/// The day that a moment is in, where the user is.
pub(crate) fn day_of(date: &NSDate) -> u32 {
    let seconds = date.timeIntervalSince1970().floor() as i64;
    u32::try_from((seconds + ahead(seconds)).div_euclid(86_400)).unwrap_or(0).min(LAST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_and_its_noon_are_the_same_day() {
        assert_eq!(rattleview::day_of(9999, 12, 31), Some(LAST));
        // Every day of some years, and the ends.
        for day in (0..3 * 366).chain(20_000..20_800).chain([LAST - 1, LAST, LAST + 1, u32::MAX]) {
            assert_eq!(day_of(&noon(day)), day.min(LAST), "{day}");
        }
    }
}
