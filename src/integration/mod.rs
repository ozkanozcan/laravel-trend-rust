//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local. The core
//! ([`crate::Interval`], [`crate::TrendValue`], [`crate::Dialect`]) never depends on it.
//!
//! Laravel Rust has no package auto-discovery and this package has nothing to register: no config section, no
//! migration, no command, so there is no service provider. Build a [`Trend`] where you need one.

mod trend;

pub use trend::{Aggregate, Bound, Trend};
