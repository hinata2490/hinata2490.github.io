//! The world calendar. All simulation time is an integer count of days.
//!
//! A year has 12 months of 30 days (360 days). The year begins with the thaw:
//! months 1–3 are spring, 4–6 summer, 7–9 autumn, 10–12 winter.

use serde::{Deserialize, Serialize};

/// Absolute day number since the epoch (day 0 = year 0, month 1, day 1).
pub type Day = i32;

pub const DAYS_PER_MONTH: i32 = 30;
pub const MONTHS_PER_YEAR: i32 = 12;
pub const DAYS_PER_SEASON: i32 = 90;
pub const DAYS_PER_YEAR: i32 = 360;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub const ALL: [Season; 4] = [Season::Spring, Season::Summer, Season::Autumn, Season::Winter];

    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }
}

/// A calendar date. `month` is 1..=12 and `day` is 1..=30.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Date {
    pub year: i32,
    pub month: i32,
    pub day: i32,
}

impl Date {
    #[inline]
    pub fn from_day(d: Day) -> Date {
        let year = d.div_euclid(DAYS_PER_YEAR);
        let doy = d.rem_euclid(DAYS_PER_YEAR);
        Date { year, month: doy / DAYS_PER_MONTH + 1, day: doy % DAYS_PER_MONTH + 1 }
    }

    #[inline]
    pub fn to_day(self) -> Day {
        self.year * DAYS_PER_YEAR + (self.month - 1) * DAYS_PER_MONTH + (self.day - 1)
    }

    #[inline]
    pub fn season(self) -> Season {
        Season::ALL[((self.month - 1) / 3) as usize]
    }
}

#[inline]
pub fn year_of(d: Day) -> i32 {
    d.div_euclid(DAYS_PER_YEAR)
}

/// Day within the year, 0..360.
#[inline]
pub fn day_of_year(d: Day) -> i32 {
    d.rem_euclid(DAYS_PER_YEAR)
}

#[inline]
pub fn season_of(d: Day) -> Season {
    Season::ALL[(day_of_year(d) / DAYS_PER_SEASON) as usize]
}

/// First day of the given year.
#[inline]
pub fn year_start(year: i32) -> Day {
    year * DAYS_PER_YEAR
}

/// Whole years elapsed between two days (never negative).
#[inline]
pub fn years_between(earlier: Day, later: Day) -> i32 {
    (later - earlier).max(0) / DAYS_PER_YEAR
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_round_trips() {
        for d in [-721, -360, -1, 0, 1, 29, 30, 359, 360, 123_456] {
            let date = Date::from_day(d);
            assert!((1..=12).contains(&date.month) && (1..=30).contains(&date.day), "{date:?}");
            assert_eq!(date.to_day(), d);
        }
        assert_eq!(Date::from_day(0), Date { year: 0, month: 1, day: 1 });
        assert_eq!(Date::from_day(359), Date { year: 0, month: 12, day: 30 });
        assert_eq!(Date::from_day(-1), Date { year: -1, month: 12, day: 30 });
    }

    #[test]
    fn seasons_follow_months() {
        assert_eq!(season_of(0), Season::Spring);
        assert_eq!(season_of(89), Season::Spring);
        assert_eq!(season_of(90), Season::Summer);
        assert_eq!(season_of(180), Season::Autumn);
        assert_eq!(season_of(270), Season::Winter);
        assert_eq!(season_of(359), Season::Winter);
        assert_eq!(season_of(360), Season::Spring);
        for d in 0..720 {
            assert_eq!(Date::from_day(d).season(), season_of(d));
        }
    }

    #[test]
    fn year_helpers() {
        assert_eq!(year_of(719), 1);
        assert_eq!(year_start(2), 720);
        assert_eq!(years_between(0, 359), 0);
        assert_eq!(years_between(0, 360), 1);
        assert_eq!(years_between(500, 100), 0);
    }
}
