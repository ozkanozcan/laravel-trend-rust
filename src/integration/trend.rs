use ::laravel::db::sqlx::AssertSqlSafe;
use ::laravel::db::{self, AnyRow, Builder, FromRow, Value, col};
use ::laravel::model::Model;
use ::laravel::numeric::Decimal;
use jiff::Timestamp;
use jiff::civil::DateTime;
use jiff::tz::Offset;

use crate::dialect::{Dialect, is_identifier_path};
use crate::error::{Error, Result};
use crate::interval::Interval;
use crate::value::{TrendValue, fill_missing};

/// The aggregate function a trend computes over each period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aggregate {
    /// `count(column)`, or `count(*)` for the column `*`.
    Count,
    /// `sum(column)`.
    Sum,
    /// `avg(column)`.
    Average,
    /// `min(column)`.
    Min,
    /// `max(column)`.
    Max,
}

/// One end of a trend's range: a UTC instant or a UTC wall-clock time.
///
/// Pass the type the date column stores. A `timestamp` column (what `table.timestamps()` and a model's
/// `Timestamp` field create) is compared with a [`Timestamp`], a `date_time` column with a
/// [`civil::DateTime`](jiff::civil::DateTime). On SQLite both are text, so a bound of the wrong kind compares by text
/// and can include or exclude rows on the boundary day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    /// An instant, converted to UTC.
    Timestamp(Timestamp),
    /// A wall-clock time, taken as UTC.
    DateTime(DateTime),
}

impl Bound {
    fn civil(self) -> DateTime {
        match self {
            Self::Timestamp(timestamp) => Offset::UTC.to_datetime(timestamp),
            Self::DateTime(date_time) => date_time,
        }
    }

    fn value(self) -> Value<'static> {
        match self {
            Self::Timestamp(timestamp) => timestamp.into(),
            Self::DateTime(date_time) => date_time.into(),
        }
    }
}

impl From<Timestamp> for Bound {
    fn from(timestamp: Timestamp) -> Self {
        Self::Timestamp(timestamp)
    }
}

impl From<DateTime> for Bound {
    fn from(date_time: DateTime) -> Self {
        Self::DateTime(date_time)
    }
}

/// Generates a trend: an aggregate per minute, hour, day, week, month or year between two dates, with `0` for the
/// periods that have no rows. The counterpart of PHP's `Flowframe\Trend\Trend`.
///
/// ```no_run
/// # use laravel_trend::Trend;
/// # use jiff::civil::date;
/// # async fn example() -> laravel_trend::Result<()> {
/// use laravel::db;
///
/// let signups = Trend::query(db::table("users"))
///     .between(date(2024, 1, 1).at(0, 0, 0, 0), date(2024, 12, 31).at(23, 59, 59, 0))
///     .per_month()
///     .count()
///     .await?;
/// # Ok(()) }
/// ```
///
/// The query keeps its own filters, joins and connection, so `Trend::model(User::query().filter(..))` trends only
/// the matching rows.
#[derive(Debug, Clone)]
#[must_use = "a trend does nothing until an aggregate runs"]
pub struct Trend {
    query: Builder,
    interval: Option<Interval>,
    range: Option<(Bound, Bound)>,
    date_column: String,
    date_alias: String,
}

impl Trend {
    /// Start a trend on a table query, such as `db::table("orders").filter(col("paid").eq(true))`.
    pub fn query(query: Builder) -> Self {
        Self {
            query,
            interval: None,
            range: None,
            date_column: "created_at".to_owned(),
            date_alias: "date".to_owned(),
        }
    }

    /// Start a trend on a model query, such as `Order::query()` or `Order::query().filter(Order::paid.eq(true))`.
    pub fn model<M: Model>(query: Builder<M>) -> Self {
        Self::query(query.select_column(col("*")))
    }

    /// The range of the trend. Rows whose date column is between `start` and `end`, both included, are aggregated,
    /// and every period from the one holding `start` to the one holding `end` appears in the result.
    pub fn between(mut self, start: impl Into<Bound>, end: impl Into<Bound>) -> Self {
        self.range = Some((start.into(), end.into()));
        self
    }

    /// Group by `interval`.
    pub fn interval(mut self, interval: Interval) -> Self {
        self.interval = Some(interval);
        self
    }

    /// Group by minute.
    pub fn per_minute(self) -> Self {
        self.interval(Interval::Minute)
    }

    /// Group by hour.
    pub fn per_hour(self) -> Self {
        self.interval(Interval::Hour)
    }

    /// Group by day.
    pub fn per_day(self) -> Self {
        self.interval(Interval::Day)
    }

    /// Group by week (see [`Interval::format`] for the week label).
    pub fn per_week(self) -> Self {
        self.interval(Interval::Week)
    }

    /// Group by month.
    pub fn per_month(self) -> Self {
        self.interval(Interval::Month)
    }

    /// Group by year.
    pub fn per_year(self) -> Self {
        self.interval(Interval::Year)
    }

    /// The date column to group and filter by, `created_at` by default. It may be qualified (`orders.paid_at`).
    pub fn date_column(mut self, column: impl Into<String>) -> Self {
        self.date_column = column.into();
        self
    }

    /// The SQL alias of the date expression, `date` by default. Use another name when `date` clashes with a column
    /// of a joined table.
    pub fn date_alias(mut self, alias: impl Into<String>) -> Self {
        self.date_alias = alias.into();
        self
    }

    /// Run `aggregate` over `column` for every period. `column` is `*` only for [`Aggregate::Count`].
    ///
    /// The aggregate is an `f64`. A period whose aggregate is SQL `NULL` (the minimum of an all-NULL column, say) is
    /// `0.0`, like a period without rows; integer sums beyond 2^53 lose precision.
    ///
    /// # Errors
    /// Fails when the interval or the range is missing, when a column name is not a plain identifier, when the
    /// periods of the range cannot be generated, or when the connection or the query fails.
    pub async fn aggregate(&self, column: &str, aggregate: Aggregate) -> Result<Vec<TrendValue>> {
        let interval = self.interval.ok_or(Error::MissingInterval)?;
        let (start, end) = self.range.ok_or(Error::MissingRange)?;

        for name in [self.date_column.as_str(), column] {
            let is_star = name == "*" && aggregate == Aggregate::Count;
            if !is_star && !is_identifier_path(name) {
                return Err(Error::InvalidColumn(name.to_owned()));
            }
        }
        if !is_identifier_path(&self.date_alias) || self.date_alias.contains('.') {
            return Err(Error::InvalidColumn(self.date_alias.clone()));
        }

        // Fail on a range that cannot be listed before any query runs.
        interval.periods(start.civil(), end.civil())?;

        let dialect = detect_dialect(&self.query)?;
        let quoted = dialect
            .quote(&self.date_column)
            .ok_or_else(|| Error::InvalidColumn(self.date_column.clone()))?;
        let date = db::raw!(AssertSqlSafe(dialect.expression(&quoted, interval)));
        let measure = match aggregate {
            Aggregate::Count => col(column).count(),
            Aggregate::Sum => col(column).sum(),
            Aggregate::Average => col(column).avg(),
            Aggregate::Min => col(column).min(),
            Aggregate::Max => col(column).max(),
        };

        // Group and order by the expression itself rather than its alias: PostgreSQL resolves a name in GROUP BY to an
        // input column first, so an alias equal to a column name would group by the wrong thing.
        let rows: Vec<Row> = self
            .query
            .clone()
            .select([date.clone().alias(&self.date_alias), measure.alias("aggregate")])
            .filter(col(&self.date_column).between(start.value(), end.value()))
            .group_by([date.clone()])
            .order_by(date.asc())
            .get()
            .await?;

        fill_missing(
            rows.into_iter().map(|row| TrendValue::new(row.date, row.aggregate)),
            interval,
            start.civil(),
            end.civil(),
        )
    }

    /// The average of `column` per period.
    ///
    /// # Errors
    /// See [`aggregate`](Self::aggregate).
    pub async fn average(&self, column: &str) -> Result<Vec<TrendValue>> {
        self.aggregate(column, Aggregate::Average).await
    }

    /// The minimum of `column` per period.
    ///
    /// # Errors
    /// See [`aggregate`](Self::aggregate).
    pub async fn min(&self, column: &str) -> Result<Vec<TrendValue>> {
        self.aggregate(column, Aggregate::Min).await
    }

    /// The maximum of `column` per period.
    ///
    /// # Errors
    /// See [`aggregate`](Self::aggregate).
    pub async fn max(&self, column: &str) -> Result<Vec<TrendValue>> {
        self.aggregate(column, Aggregate::Max).await
    }

    /// The sum of `column` per period.
    ///
    /// # Errors
    /// See [`aggregate`](Self::aggregate).
    pub async fn sum(&self, column: &str) -> Result<Vec<TrendValue>> {
        self.aggregate(column, Aggregate::Sum).await
    }

    /// The number of rows per period (`count(*)`).
    ///
    /// # Errors
    /// See [`aggregate`](Self::aggregate).
    pub async fn count(&self) -> Result<Vec<TrendValue>> {
        self.aggregate("*", Aggregate::Count).await
    }

    /// The number of rows per period where `column` is not NULL (`count(column)`).
    ///
    /// # Errors
    /// See [`aggregate`](Self::aggregate).
    pub async fn count_column(&self, column: &str) -> Result<Vec<TrendValue>> {
        self.aggregate(column, Aggregate::Count).await
    }
}

/// The dialect of the connection `query` runs on (MySQL and MariaDB share one).
///
/// The framework does not expose a query's driver, so this compiles a probe query, `year(..)`, which each driver
/// spells its own way: `strftime` on SQLite, `extract(year from ..)` on PostgreSQL, `year(..)` on MySQL and MariaDB.
/// Compiling resolves the connection but does not open it.
fn detect_dialect(query: &Builder) -> Result<Dialect> {
    let probe = query.clone().select([col("probe").year().alias("probe")]).to_sql()?;
    let text = probe.text();

    if text.contains("strftime(") {
        Ok(Dialect::Sqlite)
    } else if text.contains("extract(year from") {
        Ok(Dialect::Postgres)
    } else if text.contains("year(") {
        Ok(Dialect::MySql)
    } else {
        Err(Error::UnsupportedDriver)
    }
}

/// A row of the grouped query: the period label and its aggregate.
struct Row {
    date: String,
    aggregate: f64,
}

impl FromRow for Row {
    fn from_row(row: &AnyRow) -> ::laravel::Result<Self> {
        let date = row.try_get::<String>(0_usize)?;
        // Counts and sums arrive as integers or decimals, averages sometimes as floats, depending on the driver.
        let aggregate = match row.try_get::<Option<Decimal>>(1_usize) {
            Ok(value) => value.and_then(|decimal| decimal.to_f64()),
            Err(_) => row.try_get::<Option<f64>>(1_usize)?,
        };

        Ok(Self {
            date,
            aggregate: aggregate.unwrap_or(0.0),
        })
    }
}
