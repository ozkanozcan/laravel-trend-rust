//! The date expressions the PHP package's database adapters build, without any database connection.

use std::fmt;

use crate::interval::Interval;

/// A SQL dialect with its own date formatting function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dialect {
    /// SQLite: `strftime`.
    Sqlite,
    /// MySQL and MariaDB: `date_format`.
    MySql,
    /// PostgreSQL: `to_char`.
    Postgres,
}

impl Dialect {
    /// The format string the dialect's function takes for `interval`.
    ///
    /// These are the PHP adapters' formats, with one fix: PostgreSQL hours are `YYYY-MM-DD HH24:00` (the PHP adapter's
    /// `HH24:00:00` never matches the `Y-m-d H:00` label it merges with, so every hour showed up twice).
    #[must_use]
    pub const fn format_string(self, interval: Interval) -> &'static str {
        match (self, interval) {
            (Self::Sqlite, Interval::Minute) => "%Y-%m-%d %H:%M:00",
            (Self::Sqlite, Interval::Hour) => "%Y-%m-%d %H:00",
            (Self::Sqlite, Interval::Day) => "%Y-%m-%d",
            (Self::Sqlite, Interval::Week) => "%Y-%W",
            (Self::Sqlite, Interval::Month) => "%Y-%m",
            (Self::Sqlite, Interval::Year) => "%Y",
            (Self::MySql, Interval::Minute) => "%Y-%m-%d %H:%i:00",
            (Self::MySql, Interval::Hour) => "%Y-%m-%d %H:00",
            (Self::MySql, Interval::Day) => "%Y-%m-%d",
            (Self::MySql, Interval::Week) => "%Y-%u",
            (Self::MySql, Interval::Month) => "%Y-%m",
            (Self::MySql, Interval::Year) => "%Y",
            (Self::Postgres, Interval::Minute) => "YYYY-MM-DD HH24:MI:00",
            (Self::Postgres, Interval::Hour) => "YYYY-MM-DD HH24:00",
            (Self::Postgres, Interval::Day) => "YYYY-MM-DD",
            (Self::Postgres, Interval::Week) => "IYYY-IW",
            (Self::Postgres, Interval::Month) => "YYYY-MM",
            (Self::Postgres, Interval::Year) => "YYYY",
        }
    }

    /// The SQL that formats the already quoted `column` into the interval's label.
    #[must_use]
    pub fn expression(self, quoted_column: &str, interval: Interval) -> String {
        let format = self.format_string(interval);
        match self {
            Self::Sqlite => format!("strftime('{format}', {quoted_column})"),
            Self::MySql => format!("date_format({quoted_column}, '{format}')"),
            Self::Postgres => format!("to_char({quoted_column}, '{format}')"),
        }
    }
}

/// Whether `name` is a plain column reference: up to three dot-separated parts, each starting with a letter or an
/// underscore and holding only letters, digits and underscores (`created_at`, `orders.paid_at`).
///
/// A name that passes is safe to quote and put in SQL; anything else is refused instead of escaped.
#[must_use]
pub fn is_identifier_path(name: &str) -> bool {
    let is_identifier = |part: &str| {
        part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };

    name.split('.').count() <= 3 && name.split('.').all(is_identifier)
}

impl Dialect {
    /// Quote a column reference accepted by [`is_identifier_path`]: backticks on MySQL, double quotes elsewhere. Each
    /// dot-separated part is quoted on its own. Returns `None` when `name` is not a plain column reference.
    #[must_use]
    pub fn quote(self, name: &str) -> Option<String> {
        if !is_identifier_path(name) {
            return None;
        }
        let quote = match self {
            Self::MySql => '`',
            Self::Sqlite | Self::Postgres => '"',
        };

        Some(
            name.split('.')
                .map(|part| format!("{quote}{part}{quote}"))
                .collect::<Vec<_>>()
                .join("."),
        )
    }
}

impl fmt::Display for Dialect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Sqlite => "sqlite",
            Self::MySql => "mysql",
            Self::Postgres => "pgsql",
        })
    }
}
