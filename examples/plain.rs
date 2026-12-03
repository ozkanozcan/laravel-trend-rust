//! The framework-independent core: period labels and the merge of rows with empty periods.
//!
//! ```shell
//! cargo run --example plain --no-default-features
//! ```

use jiff::civil::date;
use laravel_trend::{Dialect, Interval, TrendValue, fill_missing};

fn main() -> laravel_trend::Result<()> {
    let start = date(2024, 1, 1).at(0, 0, 0, 0);
    let end = date(2024, 6, 30).at(23, 59, 59, 0);

    // Rows as a database returns them: only the months that have data.
    let rows = vec![TrendValue::new("2024-02", 12.0), TrendValue::new("2024-05", 3.0)];

    for value in fill_missing(rows, Interval::Month, start, end)? {
        println!("{} {}", value.date, value.aggregate);
    }

    // The date expression a query would group by, for each database.
    println!("{}", Dialect::Sqlite.expression("\"created_at\"", Interval::Month));
    println!("{}", Dialect::Postgres.expression("\"created_at\"", Interval::Week));

    Ok(())
}
