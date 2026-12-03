//! A monthly report in a Laravel Rust application. It needs a configured database with an `orders` table that has
//! `total` and `created_at` columns; it only shows how to build the trend.
//!
//! ```shell
//! cargo run --example app
//! ```

use jiff::Timestamp;
use laravel::Application;
use laravel::db::{self, col};
use laravel_trend::Trend;

/// Revenue per month of 2024, from paid orders only.
async fn revenue() -> laravel::Result<Vec<(String, f64)>> {
    let start: Timestamp = "2024-01-01T00:00:00Z".parse()?;
    let end: Timestamp = "2024-12-31T23:59:59Z".parse()?;

    let trend = Trend::query(db::table("orders").filter(col("paid").eq(true)))
        .between(start, end)
        .per_month()
        .sum("total")
        .await
        .map_err(|error| laravel::Error::new(500, error))?;

    Ok(trend.into_iter().map(|value| (value.date, value.aggregate)).collect())
}

#[tokio::main]
async fn main() -> laravel::Result<()> {
    // Trend has no service provider: nothing to register.
    let app = Application::configure().create();

    let report = app.scope(async || revenue().await).await?;
    for (month, total) in report {
        println!("{month}: {total}");
    }

    Ok(())
}
