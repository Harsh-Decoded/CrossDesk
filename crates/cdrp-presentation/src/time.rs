//! Times and durations as the screens write them.

use std::fmt;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];
/// From this many days on, a date also names its year.
const DAYS_WITHOUT_YEAR: i64 = 330;
const DAYS_IN_WEEK: i64 = 7;

/// The clock of the device, in the time zone of its user.
pub trait LocalClock: Send + Sync {
    /// Seconds since 1970, in UTC.
    fn now(&self) -> u64;
    /// The same moment on the clock on the wall.
    fn local(&self, unix_time: u64) -> LocalTime;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub year: i32,
    /// 1 to 12
    pub month: u8,
    /// 1 to 31
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

impl LocalTime {
    /// Days since 1 January 1970. Counts dates only, so it is the same all day long.
    pub fn day_number(&self) -> i64 {
        // Years start in March here, so that a leap day is the last day of a year.
        let month = i64::from(self.month);
        let year = i64::from(self.year) - i64::from(month <= 2);
        let month_from_march = (month + 9) % 12;
        let day_of_year = (153 * month_from_march + 2) / 5 + i64::from(self.day) - 1;
        let leap_days = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
        year * 365 + leap_days + day_of_year - 719_468
    }

    /// 0 is Monday.
    fn day_of_week(&self) -> i64 {
        // 1 January 1970 was a Thursday.
        (self.day_number() + 3).rem_euclid(DAYS_IN_WEEK)
    }

    fn weekday(&self) -> &'static str {
        let index = self.day_of_week() as usize;
        WEEKDAYS.get(index).copied().unwrap_or_default()
    }

    fn month_name(&self) -> &'static str {
        let index = usize::from(self.month).wrapping_sub(1);
        MONTHS.get(index).copied().unwrap_or_default()
    }

    /// "16 Dec"
    pub fn short_date(&self) -> String {
        let month: String = self.month_name().chars().take(3).collect();
        format!("{} {month}", self.day)
    }
}

impl fmt::Display for LocalTime {
    /// "08:40"
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.hour, self.minute)
    }
}

/// A moment seen from now.
pub(crate) struct Moment {
    time: LocalTime,
    days_ago: i64,
}

impl Moment {
    pub(crate) fn new(clock: &dyn LocalClock, unix_time: u64) -> Self {
        let time = clock.local(unix_time);
        Self {
            time,
            days_ago: clock.local(clock.now()).day_number() - time.day_number(),
        }
    }

    /// Before today, but not before Monday.
    fn is_this_week(&self) -> bool {
        self.days_ago > 0 && self.time.day_of_week() + self.days_ago < DAYS_IN_WEEK
    }

    fn date(&self) -> String {
        if self.days_ago < DAYS_WITHOUT_YEAR {
            self.time.short_date()
        } else {
            format!("{} {}", self.time.short_date(), self.time.year)
        }
    }

    /// In a list: "08:40" today, "Mon" this week, "16 Dec" before that.
    pub(crate) fn in_list(&self) -> String {
        match self.days_ago {
            0 => self.time.to_string(),
            _ if self.is_this_week() => self.time.weekday().chars().take(3).collect(),
            _ => self.date(),
        }
    }

    /// The day of an entry in the log: "Today", "Yesterday", "18 Dec".
    pub(crate) fn day_in_log(&self) -> String {
        match self.days_ago {
            0 => "Today".to_owned(),
            1 => "Yesterday".to_owned(),
            _ => self.date(),
        }
    }

    /// Under a chart: "Today", "21 Dec", "9 Dec".
    pub(crate) fn day_in_chart(&self) -> String {
        match self.days_ago {
            0 => "Today".to_owned(),
            _ => self.date(),
        }
    }

    /// In the log: "Today 09:14", "Yesterday 17:52", "18 Dec 16:03".
    pub(crate) fn in_log(&self) -> String {
        format!("{} {}", self.day_in_log(), self.time)
    }

    /// Alone on a page: "Today at 08:40", "Monday at 15:22", "18 December at 08:02".
    pub(crate) fn on_page(&self) -> String {
        let day = match self.days_ago {
            0 => "Today".to_owned(),
            _ if self.is_this_week() => self.time.weekday().to_owned(),
            days if days < DAYS_WITHOUT_YEAR => {
                format!("{} {}", self.time.day, self.time.month_name())
            }
            _ => format!(
                "{} {} {}",
                self.time.day,
                self.time.month_name(),
                self.time.year
            ),
        };
        format!("{day} at {}", self.time)
    }

    /// Inside a sentence: "today at 09:14", "yesterday at 17:52", "18 Dec at 16:03".
    pub(crate) fn in_sentence(&self) -> String {
        let day = match self.days_ago {
            0 => "today".to_owned(),
            1 => "yesterday".to_owned(),
            _ => self.date(),
        };
        format!("{day} at {}", self.time)
    }

    /// After "since": "09:14", or "yesterday 23:50".
    pub(crate) fn since(&self) -> String {
        match self.days_ago {
            0 => self.time.to_string(),
            1 => format!("yesterday {}", self.time),
            _ => self.in_log(),
        }
    }

    pub(crate) fn clock_time(&self) -> String {
        self.time.to_string()
    }
}

/// In a table: "27 min", "1 h 5 min".
pub fn short_duration(seconds: u64) -> String {
    let minutes = seconds / 60;
    match (minutes / 60, minutes % 60) {
        (0, 0) => "Under 1 min".to_owned(),
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} h"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

/// In a sentence: "12 minutes", "1 hour 5 minutes".
pub(crate) fn long_duration(seconds: u64) -> String {
    let count = |number: u64, unit: &str| match number {
        1 => format!("1 {unit}"),
        _ => format!("{number} {unit}s"),
    };
    let minutes = seconds / 60;
    match (minutes / 60, minutes % 60) {
        (0, 0) => "less than a minute".to_owned(),
        (0, minutes) => count(minutes, "minute"),
        (hours, 0) => count(hours, "hour"),
        (hours, minutes) => format!("{} {}", count(hours, "hour"), count(minutes, "minute")),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use proptest::prelude::*;

    const DAY: u64 = 24 * 60 * 60;
    /// 2026-12-22 10:45 UTC, a Tuesday.
    pub(crate) const NOW: u64 = 1_797_936_300;

    /// A clock that stands still, in UTC.
    pub(crate) struct StoppedClock(pub u64);

    impl LocalClock for StoppedClock {
        fn now(&self) -> u64 {
            self.0
        }

        fn local(&self, unix_time: u64) -> LocalTime {
            let minutes = unix_time / 60;
            let days = (unix_time / DAY) as i64;
            let mut time = LocalTime {
                year: 1970,
                month: 1,
                day: 1,
                hour: (minutes / 60 % 24) as u8,
                minute: (minutes % 60) as u8,
            };
            let starts_after = |time: LocalTime| time.day_number() > days;
            while !starts_after(LocalTime {
                year: time.year + 1,
                ..time
            }) {
                time.year += 1;
            }
            while time.month < 12
                && !starts_after(LocalTime {
                    month: time.month + 1,
                    ..time
                })
            {
                time.month += 1;
            }
            time.day += (days - time.day_number()) as u8;
            time
        }
    }

    fn moment(unix_time: u64) -> Moment {
        Moment::new(&StoppedClock(NOW), unix_time)
    }

    #[test]
    fn today_is_a_time() {
        let earlier = moment(NOW - 2 * 60 * 60 - 5 * 60);
        assert_eq!(earlier.in_list(), "08:40");
        assert_eq!(earlier.in_log(), "Today 08:40");
        assert_eq!(earlier.on_page(), "Today at 08:40");
        assert_eq!(earlier.in_sentence(), "today at 08:40");
        assert_eq!(earlier.since(), "08:40");
    }

    #[test]
    fn this_week_is_a_day() {
        let yesterday = moment(NOW - DAY);
        assert_eq!(yesterday.in_list(), "Mon");
        assert_eq!(yesterday.in_log(), "Yesterday 10:45");
        assert_eq!(yesterday.on_page(), "Monday at 10:45");
        assert_eq!(yesterday.since(), "yesterday 10:45");
    }

    #[test]
    fn before_that_it_is_a_date() {
        assert_eq!(moment(NOW - 2 * DAY).in_list(), "20 Dec", "last Sunday");
        assert_eq!(moment(NOW - 6 * DAY).in_log(), "16 Dec 10:45");
        assert_eq!(moment(NOW - 7 * DAY).in_list(), "15 Dec");
        assert_eq!(moment(NOW - 7 * DAY).on_page(), "15 December at 10:45");
        assert_eq!(moment(NOW - 365 * DAY).in_list(), "22 Dec 2025");
        assert_eq!(
            moment(NOW - 365 * DAY).on_page(),
            "22 December 2025 at 10:45"
        );
    }

    #[test]
    fn midnight_makes_a_new_day() {
        let midnight = NOW / DAY * DAY;
        let before = Moment::new(&StoppedClock(midnight), midnight - 60);
        assert_eq!(before.in_log(), "Yesterday 23:59");
    }

    #[test]
    fn known_dates_have_the_right_number() {
        let number = |year, month, day| {
            LocalTime {
                year,
                month,
                day,
                hour: 0,
                minute: 0,
            }
            .day_number()
        };
        assert_eq!(number(1970, 1, 1), 0);
        assert_eq!(number(2000, 3, 1), 11_017);
        assert_eq!(number(2024, 2, 29) + 1, number(2024, 3, 1));
        assert_eq!(number(2026, 12, 22), (NOW / DAY) as i64);
    }

    #[test]
    fn durations_are_short_in_tables_and_words_in_sentences() {
        assert_eq!(short_duration(20), "Under 1 min");
        assert_eq!(short_duration(27 * 60 + 59), "27 min");
        assert_eq!(short_duration(65 * 60), "1 h 5 min");
        assert_eq!(short_duration(120 * 60), "2 h");
        assert_eq!(long_duration(20), "less than a minute");
        assert_eq!(long_duration(60), "1 minute");
        assert_eq!(long_duration(12 * 60), "12 minutes");
        assert_eq!(long_duration(65 * 60), "1 hour 5 minutes");
        assert_eq!(long_duration(121 * 60), "2 hours 1 minute");
    }

    proptest! {
        #[test]
        fn each_day_is_one_later_than_the_last(day in 0u64..40_000) {
            let clock = StoppedClock(0);
            prop_assert_eq!(clock.local(day * DAY).day_number(), day as i64);
        }
    }
}
