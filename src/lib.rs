//! Trends for [Laravel Rust](https://laravel.com/rust): grouped aggregates per minute, hour, day, week, month or
//! year, with empty periods filled with `0`. The Rust counterpart of
//! [`flowframe/laravel-trend`](https://github.com/Flowframe/laravel-trend).
//!
//! The crate has two layers:
//!
//! - The **core** ([`Interval`], [`TrendValue`], [`fill_missing`], [`Dialect`]) is pure logic: period generation, label
//!   formats, the database date expressions and the merge of rows with empty periods. It has no database and no
//!   framework, and compiles with `--no-default-features`.
//! - The **`laravel` feature** (on by default) adds [`Trend`], which runs the grouped aggregate through the
//!   framework's query builder on a model query or a table query.
//!
//! All dates are UTC wall-clock times, the way Laravel Rust stores timestamps.

mod dialect;
mod error;
mod interval;
mod value;

#[cfg(feature = "laravel")]
pub mod integration;

pub use dialect::{Dialect, is_identifier_path};
pub use error::{Error, Result};
pub use interval::{Interval, MAX_PERIODS};
pub use value::{TrendValue, fill_missing};

#[cfg(feature = "laravel")]
pub use integration::{Aggregate, Bound, Trend};
