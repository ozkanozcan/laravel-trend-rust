# laravel-trend

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

Trends for [Laravel Rust](https://laravel.com/rust): count, sum, average, min and max per minute, hour, day, week,
month or year between two dates, with `0` for the periods that have no rows. Ready for charts and reports.

It is the Laravel Rust counterpart of [`flowframe/laravel-trend`](https://github.com/Flowframe/laravel-trend) for PHP
Laravel. The API, the aggregates and the period labels follow that package; credit for the design goes to its author,
Lars Klopstra, and its contributors. This crate is a new implementation, not affiliated with Flowframe. The original MIT
copyright notice is kept in [NOTICE](NOTICE).

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x and 0.2.x) is pre-1.0 and its API may change. All framework code lives in
> the `integration` module behind the `laravel` feature, so a framework change only touches that layer. Periods, labels
> and merging do not depend on the framework or on a database.

## Installation

```shell
cargo add laravel-trend
```

Without the framework (periods, labels, gap filling and the SQL date expressions only):

```shell
cargo add laravel-trend --no-default-features
```

## Registering

There is nothing to register. Laravel Rust has no package auto-discovery, and this package has no config section,
migration or command, so it has no service provider. Build a `Trend` where you need one, inside a handler or any code
that runs in the application.

## Usage

Start from a model query or a table query, give the range and the interval, then run an aggregate.

```rust
use jiff::Timestamp;
use laravel::db::{self, col};
use laravel_trend::Trend;

let start: Timestamp = "2024-01-01T00:00:00Z".parse()?;
let end: Timestamp = "2024-12-31T23:59:59Z".parse()?;

// Totals per month of a model
let signups = Trend::model(User::query())
    .between(start, end)
    .per_month()
    .count()
    .await?;

// Average weight of users whose name starts with "a", per year (a model query keeps its filters)
let weight = Trend::model(User::query().filter(User::name.starts_with("a")))
    .between(start, end)
    .per_year()
    .average("weight")
    .await?;

// A table query works the same way
let revenue = Trend::query(db::table("orders").filter(col("paid").eq(true)))
    .between(start, end)
    .per_day()
    .sum("total")
    .await?;

for value in revenue {
    println!("{}: {}", value.date, value.aggregate); // "2024-03-09: 120.5"
}
```

The result is a `Vec<TrendValue>` sorted by date. `TrendValue { date: String, aggregate: f64 }` carries the period
label and the aggregate; periods without rows are `0.0`.

| PHP | Rust |
| --- | --- |
| `Trend::model(User::class)` | `Trend::model(User::query())` |
| `Trend::query(User::where(..))` | `Trend::model(User::query().filter(..))` or `Trend::query(db::table("users").filter(..))` |
| `->between(start, end)` | `.between(start, end)` with `Timestamp` or `civil::DateTime` |
| `->perMinute()` .. `->perYear()` | `.per_minute()` .. `.per_year()`, or `.interval(Interval::Day)` |
| `->dateColumn('paid_at')` | `.date_column("paid_at")` (default `created_at`) |
| `->dateAlias('d')` | `.date_alias("d")` (default `date`) |
| `->count()` / `->count('col')` | `.count()` / `.count_column("col")` |
| `->sum('c')`, `average`, `min`, `max` | `.sum("c")`, `.average("c")`, `.min("c")`, `.max("c")` |
| `->aggregate('c', 'sum')` | `.aggregate("c", Aggregate::Sum)` |

### Dates

Dates are UTC, the way Laravel Rust stores timestamps. Pass the type the date column holds: a `Timestamp` for a
`timestamp` column (what `table.timestamps()` and a model's `Timestamp` field create), a `civil::DateTime` for a
`date_time` column. Both ends are included.

### Period labels

The labels are the PHP package's formats:

| Interval | Label | Example |
| --- | --- | --- |
| minute | `Y-m-d H:i:00` | `2024-03-09 07:05:00` |
| hour | `Y-m-d H:00` | `2024-03-09 07:00` |
| day | `Y-m-d` | `2024-03-09` |
| week | `Y-W` | `2024-10` |
| month | `Y-m` | `2024-03` |
| year | `Y` | `2024` |

Weeks start on Monday. As in the PHP package, the week label is the calendar year plus the ISO-8601 week number, so
the days of ISO week 1 that fall in December are labelled `2024-01`. Be aware that the database side of a weekly trend
uses the database's own week function (`%W` on SQLite, `%u` on MySQL, `IW` on PostgreSQL), which number weeks
differently around the new year, exactly as in the PHP package; weekly trends are most reliable mid-year or in years
that start on a Monday. Use day or month intervals when exact week boundaries matter.

### Differences from the PHP package

- Periods start at the beginning of the period holding `start`, so a partial last period (a range ending on March 10th
  per month) still gets its zero row, and month steps never overflow (Jan 31 plus a month is February).
- The column names and the alias must be plain identifiers (`created_at`, `orders.paid_at`); anything else is an error
  instead of being put in SQL.
- PostgreSQL hours use `YYYY-MM-DD HH24:00`, which matches the `Y-m-d H:00` label (the PHP adapter's `HH24:00:00` does
  not, and doubles every hour).
- A range of more than one million periods is refused (`Error::TooManyPeriods`).
- The aggregate is an `f64`. A `NULL` aggregate is `0.0`; integer sums beyond 2^53 lose precision.

### Without the framework

```rust
use jiff::civil::date;
use laravel_trend::{Interval, TrendValue, fill_missing};

let rows = vec![TrendValue::new("2024-02", 12.0)];
let start = date(2024, 1, 1).at(0, 0, 0, 0);
let end = date(2024, 3, 31).at(23, 59, 59, 0);

let values = fill_missing(rows, Interval::Month, start, end)?;
// 2024-01 0, 2024-02 12, 2024-03 0
```

`Dialect::Sqlite.expression("created_at", Interval::Month)` gives the `strftime(..)` expression to group by, and the
same for `MySql` and `Postgres`.

## Databases

SQLite, MySQL, MariaDB and PostgreSQL, like the PHP package. The grouped query is built with the framework's query
builder and the driver is detected from the connection the query runs on.

## Feature flags

| Feature | Default | What it adds |
| --- | --- | --- |
| `laravel` | yes | `Trend`, on top of `laravel-rust`'s database support. Needs a backend feature below. |
| `sqlite` | yes | SQLite backend. |
| `postgres` | no | PostgreSQL backend: `default-features = false, features = ["laravel", "postgres"]`. |
| `mysql` | no | MySQL and MariaDB backend. |

## Testing

```shell
cargo test                       # core tests and the integration tests on in-memory SQLite
cargo test --no-default-features # core only
```

The integration tests run the framework's query builder against SQLite. The MySQL and PostgreSQL date expressions are
unit-tested as strings and compile with their features, but have not been run against live servers.

## Credits

- [Lars Klopstra](https://github.com/flowframe) and the contributors of
  [`flowframe/laravel-trend`](https://github.com/Flowframe/laravel-trend), the package this one follows.

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-trend-rust): I reply within one working day.

## License

MIT, see [LICENSE](LICENSE). The original package's MIT notice is in [NOTICE](NOTICE).
