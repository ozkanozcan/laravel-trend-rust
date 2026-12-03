//! Typed errors.

/// Result type used across the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong while building a trend.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The interval name is not one of `minute`, `hour`, `day`, `week`, `month` or `year`.
    #[error("Invalid interval [{0}].")]
    InvalidInterval(String),
    /// The period list would be larger than [`MAX_PERIODS`](crate::MAX_PERIODS).
    #[error("The range holds more than {limit} periods, use a larger interval or a shorter range.")]
    TooManyPeriods {
        /// The limit that was exceeded.
        limit: usize,
    },
    /// A date could not be computed, because it is outside the supported calendar range.
    #[error("Date out of range: {0}")]
    DateOutOfRange(#[source] jiff::Error),
    /// `between(start, end)` was not called.
    #[error("The trend needs a range: call between(start, end).")]
    MissingRange,
    /// No interval was chosen: call `per_minute`, `per_hour`, `per_day`, `per_week`, `per_month` or `per_year`.
    #[error("The trend needs an interval: call per_day(), per_month() or one of the other intervals.")]
    MissingInterval,
    /// A column name or the date alias is not a plain identifier (letters, digits and underscores, optionally
    /// `table.column`).
    #[error("Invalid column name [{0}].")]
    InvalidColumn(String),
    /// The database driver is not SQLite, MySQL, MariaDB or PostgreSQL.
    #[error("Unsupported database driver, the connection is not SQLite, MySQL, MariaDB or PostgreSQL.")]
    UnsupportedDriver,
    /// The framework failed to resolve the connection, run the query or decode a row.
    #[cfg(feature = "laravel")]
    #[error("{0}")]
    Database(::laravel::Error),
}

#[cfg(feature = "laravel")]
impl From<::laravel::Error> for Error {
    fn from(error: ::laravel::Error) -> Self {
        Self::Database(error)
    }
}
