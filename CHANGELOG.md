# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.2.2] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.3 to 0.4 (`laravel-rust = ">=0.3, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.2.1] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.3 (`laravel-rust = ">=0.3, <0.5"`). No code
  changes; the package builds and its tests pass on 0.4.

## [0.2.0] - 2026-12-09

### Changed

- Requires Laravel Rust 0.3 (`laravel-rust = "0.3"`), which replaced sqlx with its own database drivers. The
  integration uses the renamed `laravel::db` types (`Transaction`, `Connection`, `Row`). Applications on Laravel
  Rust 0.2 or older stay on the previous release of this package.

## [0.1.1] - 2026-12-05

### Changed

- The `laravel` feature now accepts Laravel Rust 0.2 as well as 0.1 (`laravel-rust = ">=0.1, <0.3"`). No code
  changes; the package builds and its tests pass on both lines.

## [0.1.0] - 2026-12-02

First release: the Laravel Rust counterpart of `flowframe/laravel-trend`.

### Added

- Core (no framework, no database): `Interval` (minute, hour, day, week, month, year) with the PHP label formats,
  `start_of_period`, `periods` and `labels`; `fill_missing`, which merges grouped rows with a `0` for every empty
  period and sorts by label; `TrendValue { date, aggregate }`; `Dialect` with the SQLite, MySQL and PostgreSQL date
  expressions of the PHP adapters.
- `laravel` feature (default): `Trend::model` and `Trend::query`, `between`, `per_minute` / `per_hour` / `per_day` /
  `per_week` / `per_month` / `per_year`, `date_column`, `date_alias`, and the aggregates `count`, `count_column`,
  `sum`, `average`, `min`, `max` (or `aggregate(column, Aggregate)`), run through the framework's query builder.
  Backend features `sqlite` (default), `postgres` and `mysql`.

### Differences from the PHP package

- Periods start at the beginning of the period holding `start`, so a partial last period still gets its zero row, and
  month steps never overflow (Jan 31 plus a month is February, not March).
- Columns and the alias must be plain identifiers and are quoted; anything else is an error.
- PostgreSQL hours use `YYYY-MM-DD HH24:00`, which matches the `Y-m-d H:00` label (the PHP adapter's `HH24:00:00`
  does not).
- A range of more than one million periods is refused.
