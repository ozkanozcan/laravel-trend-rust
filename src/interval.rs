//! Intervals, the labels of their periods and the list of periods between two datetimes.

use std::fmt;
use std::str::FromStr;

use jiff::ToSpan;
use jiff::civil::DateTime;

use crate::error::{Error, Result};

/// The most periods [`Interval::periods`] will produce. It protects against a per-minute trend over years.
pub const MAX_PERIODS: usize = 1_000_000;

/// The size of the periods a trend groups by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Interval {
    /// One period per minute.
    Minute,
    /// One period per hour.
    Hour,
    /// One period per day.
    Day,
    /// One period per week (weeks start on Monday).
    Week,
    /// One period per month.
    Month,
    /// One period per year.
    Year,
}

impl Interval {
    /// The name the PHP package uses: `minute`, `hour`, `day`, `week`, `month` or `year`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Minute => "minute",
            Self::Hour => "hour",
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
        }
    }

    /// The label of the period `date` falls in, with the same formats as the PHP package (`Y-m-d H:i:00`,
    /// `Y-m-d H:00`, `Y-m-d`, `Y-W`, `Y-m`, `Y`).
    ///
    /// The week format is the calendar year followed by the ISO-8601 week number, exactly as PHP's `Y-W`. Around the new
    /// year the two can disagree (2024-12-30 is `2024-01`).
    #[must_use]
    pub fn format(self, date: DateTime) -> String {
        let year = date.year();
        match self {
            Self::Minute => format!(
                "{year:04}-{:02}-{:02} {:02}:{:02}:00",
                date.month(),
                date.day(),
                date.hour(),
                date.minute()
            ),
            Self::Hour => format!("{year:04}-{:02}-{:02} {:02}:00", date.month(), date.day(), date.hour()),
            Self::Day => format!("{year:04}-{:02}-{:02}", date.month(), date.day()),
            Self::Week => format!("{year:04}-{:02}", date.date().iso_week_date().week()),
            Self::Month => format!("{year:04}-{:02}", date.month()),
            Self::Year => format!("{year:04}"),
        }
    }

    /// The first instant of the period `date` falls in: the minute, hour or day start, the Monday of the week, the
    /// first of the month or the first of the year.
    #[must_use]
    pub fn start_of_period(self, date: DateTime) -> DateTime {
        let day = date.date();
        match self {
            Self::Minute => day.at(date.hour(), date.minute(), 0, 0),
            Self::Hour => day.at(date.hour(), 0, 0, 0),
            Self::Day => day.at(0, 0, 0, 0),
            Self::Week => {
                let offset = i32::from(day.weekday().to_monday_zero_offset());
                // Monday of the week, or the earliest representable day when that is out of range.
                day.checked_sub(offset.days()).unwrap_or(day).at(0, 0, 0, 0)
            }
            Self::Month => date.first_of_month().date().at(0, 0, 0, 0),
            Self::Year => date.first_of_year().date().at(0, 0, 0, 0),
        }
    }

    /// The start of the period after the one that starts at `period_start`.
    ///
    /// # Errors
    /// Fails when the result is outside the supported calendar range.
    pub fn next_period(self, period_start: DateTime) -> Result<DateTime> {
        let step = match self {
            Self::Minute => 1.minute(),
            Self::Hour => 1.hour(),
            Self::Day => 1.day(),
            Self::Week => 1.week(),
            Self::Month => 1.month(),
            Self::Year => 1.year(),
        };

        period_start.checked_add(step).map_err(Error::DateOutOfRange)
    }

    /// The start of every period from the one `start` falls in to the one `end` falls in, in order.
    ///
    /// The PHP package steps from `start` itself and so leaves out the zero row of a partial last period; starting at
    /// the beginning of the period keeps every period that can hold a row. An `end` before `start` gives no periods.
    ///
    /// # Errors
    /// Fails with [`Error::TooManyPeriods`] beyond [`MAX_PERIODS`] periods, and when a date is out of range.
    pub fn periods(self, start: DateTime, end: DateTime) -> Result<Vec<DateTime>> {
        let mut periods = Vec::new();
        if end < start {
            return Ok(periods);
        }

        let last = self.start_of_period(end);
        let mut current = self.start_of_period(start);
        while current <= last {
            if periods.len() >= MAX_PERIODS {
                return Err(Error::TooManyPeriods { limit: MAX_PERIODS });
            }
            periods.push(current);
            current = match self.next_period(current) {
                Ok(next) => next,
                // The last representable period: nothing follows it.
                Err(_) if current == last => break,
                Err(error) => return Err(error),
            };
        }

        Ok(periods)
    }

    /// The labels of [`periods`](Self::periods).
    ///
    /// # Errors
    /// The same as [`periods`](Self::periods).
    pub fn labels(self, start: DateTime, end: DateTime) -> Result<Vec<String>> {
        Ok(self
            .periods(start, end)?
            .into_iter()
            .map(|period| self.format(period))
            .collect())
    }
}

impl fmt::Display for Interval {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl FromStr for Interval {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        match text {
            "minute" => Ok(Self::Minute),
            "hour" => Ok(Self::Hour),
            "day" => Ok(Self::Day),
            "week" => Ok(Self::Week),
            "month" => Ok(Self::Month),
            "year" => Ok(Self::Year),
            other => Err(Error::InvalidInterval(other.to_owned())),
        }
    }
}
