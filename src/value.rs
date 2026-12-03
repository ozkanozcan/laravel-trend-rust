//! The trend result and the merge of database rows with empty periods.

use std::collections::HashSet;

use jiff::civil::DateTime;

use crate::error::Result;
use crate::interval::Interval;

/// One period of a trend: its label and the aggregate computed over it.
#[derive(Debug, Clone, PartialEq)]
pub struct TrendValue {
    /// The period label, formatted by [`Interval::format`], such as `2024-03` for a month.
    pub date: String,
    /// The aggregate. Periods without rows are `0.0`.
    pub aggregate: f64,
}

impl TrendValue {
    /// Create a value.
    #[must_use]
    pub fn new(date: impl Into<String>, aggregate: f64) -> Self {
        Self {
            date: date.into(),
            aggregate,
        }
    }
}

/// Merge grouped database rows with a zero for every period between `start` and `end`, as the PHP package's
/// `mapValuesToDates` does: a row wins over the placeholder of its period, only the first row of a label is kept, and
/// the result is sorted by label.
///
/// # Errors
/// Fails when the periods of the range cannot be generated, see [`Interval::periods`].
pub fn fill_missing(
    rows: impl IntoIterator<Item = TrendValue>,
    interval: Interval,
    start: DateTime,
    end: DateTime,
) -> Result<Vec<TrendValue>> {
    let mut seen = HashSet::new();
    let mut values: Vec<TrendValue> = rows.into_iter().filter(|row| seen.insert(row.date.clone())).collect();

    for label in interval.labels(start, end)? {
        if seen.insert(label.clone()) {
            values.push(TrendValue::new(label, 0.0));
        }
    }

    values.sort_by(|left, right| left.date.cmp(&right.date));

    Ok(values)
}
