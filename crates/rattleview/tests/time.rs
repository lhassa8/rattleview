use rattleview::{Date, date, day_of, iso, weekday_name};

fn is_leap(year: u32) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

/// Walks through 2,000 years a day at a time, and counts the date itself.
#[test]
fn each_day_has_the_next_date() {
    let mut now = Date { year: 1970, month: 1, day: 1, weekday: 3 };
    for day in 0..730_485 {
        assert_eq!(date(day), now, "day {day}");
        assert_eq!(day_of(now.year, now.month, now.day), Some(day));
        let last = match now.month {
            2 => 28 + u32::from(is_leap(now.year)),
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        now.weekday = (now.weekday + 1) % 7;
        now.day += 1;
        if now.day > last {
            (now.day, now.month) = (1, now.month + 1);
        }
        if now.month > 12 {
            (now.month, now.year) = (1, now.year + 1);
        }
    }
    assert_eq!(now.year, 3970);
}

#[test]
fn knows_what_isnt_a_date() {
    for (year, month, day) in [(2025, 2, 29), (2100, 2, 29), (2026, 4, 31), (2026, 0, 1), (2026, 13, 1), (2026, 1, 0), (1969, 12, 31), (u32::MAX, 1, 1)] {
        assert_eq!(day_of(year, month, day), None, "{year}-{month}-{day}");
    }
    assert_eq!((iso(20_816).as_str(), weekday_name(date(20_816).weekday)), ("2026-12-29", "Tuesday"));
    assert!(date(u32::MAX).year > 11_000_000);
}
