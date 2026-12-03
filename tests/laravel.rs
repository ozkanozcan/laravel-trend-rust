//! The Laravel Rust integration, on the framework's in-memory SQLite.
#![cfg(feature = "laravel")]

use jiff::Timestamp;
use jiff::civil::date;
use laravel::config::database::ConnectionConfig;
use laravel::db::{self, col};
use laravel::model::model;
use laravel::prelude::*;
use laravel_trend::{Aggregate, Error, Interval, Trend, TrendValue};

#[model(table = "orders")]
pub struct Order {
    pub id: i64,
    pub amount: i64,
    pub status: String,
    pub note: Option<String>,
    pub shipped_at: Option<jiff::civil::DateTime>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

fn ts(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_config(|config, _| {
            let mut connection = ConnectionConfig::new("sqlite::memory:");
            connection.max_connections = 1;
            config.database.default = "app".into();
            config.database.add_connection("app", connection);
        })
        .create()
}

/// An application with the `orders` table and a few rows.
///
/// | created_at          | amount | status  | note |
/// | ------------------- | ------ | ------- | ---- |
/// | 2023-12-31 23:59:59 | 1000   | paid    |      |
/// | 2024-01-05 10:00:00 | 10     | paid    | x    |
/// | 2024-01-05 18:30:00 | 30     | pending |      |
/// | 2024-01-20 09:15:00 | 20     | paid    | y    |
/// | 2024-03-10 12:00:00 | 5      | paid    |      |
/// | 2024-03-31 23:59:59 | 7      | paid    |      |
/// | 2025-01-01 00:00:00 | 2000   | paid    |      |
async fn seeded() -> Application {
    let app = app();

    app.scope(async || {
        db::transaction(async |tx| {
            tx.schema()
                .create("orders", |table| {
                    table.id();
                    table.big_integer("amount");
                    table.string("status");
                    table.string("note").nullable();
                    table.date_time("shipped_at").nullable();
                    table.timestamps();
                })
                .await
        })
        .await?;

        let rows = [
            ("2023-12-31T23:59:59Z", 1000, "paid", None),
            ("2024-01-05T10:00:00Z", 10, "paid", Some("x")),
            ("2024-01-05T18:30:00Z", 30, "pending", None),
            ("2024-01-20T09:15:00Z", 20, "paid", Some("y")),
            ("2024-03-10T12:00:00Z", 5, "paid", None),
            ("2024-03-31T23:59:59Z", 7, "paid", None),
            ("2025-01-01T00:00:00Z", 2000, "paid", None),
        ];
        for (created_at, amount, status, note) in rows {
            db::table("orders")
                .insert(db::values! { amount: amount, status: status, note: note, created_at: ts(created_at) })
                .await?;
        }

        Ok::<_, laravel::Error>(())
    })
    .await
    .unwrap();

    app
}

fn year_2024() -> (Timestamp, Timestamp) {
    (ts("2024-01-01T00:00:00Z"), ts("2024-12-31T23:59:59Z"))
}

fn pairs(values: Vec<TrendValue>) -> Vec<(String, f64)> {
    values.into_iter().map(|value| (value.date, value.aggregate)).collect()
}

fn expected(values: &[(&str, f64)]) -> Vec<(String, f64)> {
    values
        .iter()
        .map(|(date, value)| ((*date).to_owned(), *value))
        .collect()
}

#[laravel::test]
async fn counts_per_month_and_fills_empty_months_with_zero() {
    let app = seeded().await;
    let (start, end) = year_2024();

    let values = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .between(start, end)
                .per_month()
                .count()
                .await
        })
        .await
        .unwrap();

    assert_eq!(
        pairs(values),
        expected(&[
            ("2024-01", 3.0),
            ("2024-02", 0.0),
            ("2024-03", 2.0),
            ("2024-04", 0.0),
            ("2024-05", 0.0),
            ("2024-06", 0.0),
            ("2024-07", 0.0),
            ("2024-08", 0.0),
            ("2024-09", 0.0),
            ("2024-10", 0.0),
            ("2024-11", 0.0),
            ("2024-12", 0.0),
        ])
    );
}

#[laravel::test]
async fn a_model_query_keeps_its_filters() {
    let app = seeded().await;
    let (start, end) = year_2024();

    let values = app
        .scope(async || {
            Trend::model(Order::query().filter(Order::status.eq("paid")))
                .between(start, end)
                .per_month()
                .count()
                .await
        })
        .await
        .unwrap();
    let values = pairs(values);

    assert_eq!(values.len(), 12);
    assert_eq!(values[0], ("2024-01".to_owned(), 2.0));
    assert_eq!(values[2], ("2024-03".to_owned(), 2.0));
}

#[laravel::test]
async fn a_table_query_keeps_its_filters() {
    let app = seeded().await;
    let (start, end) = year_2024();

    let values = app
        .scope(async || {
            Trend::query(db::table("orders").filter(col("status").eq("pending")))
                .between(start, end)
                .per_year()
                .count()
                .await
        })
        .await
        .unwrap();

    assert_eq!(pairs(values), expected(&[("2024", 1.0)]));
}

#[laravel::test]
async fn sum_average_min_and_max_per_day() {
    let app = seeded().await;
    let start = ts("2024-01-04T00:00:00Z");
    let end = ts("2024-01-06T23:59:59Z");

    let trend = Trend::query(db::table("orders")).between(start, end).per_day();
    let (sum, average, min, max) = app
        .scope(async || {
            Ok::<_, laravel::Error>((
                trend.sum("amount").await,
                trend.average("amount").await,
                trend.min("amount").await,
                trend.max("amount").await,
            ))
        })
        .await
        .unwrap();

    assert_eq!(
        pairs(sum.unwrap()),
        expected(&[("2024-01-04", 0.0), ("2024-01-05", 40.0), ("2024-01-06", 0.0)])
    );
    assert_eq!(
        pairs(average.unwrap()),
        expected(&[("2024-01-04", 0.0), ("2024-01-05", 20.0), ("2024-01-06", 0.0)])
    );
    assert_eq!(
        pairs(min.unwrap()),
        expected(&[("2024-01-04", 0.0), ("2024-01-05", 10.0), ("2024-01-06", 0.0)])
    );
    assert_eq!(
        pairs(max.unwrap()),
        expected(&[("2024-01-04", 0.0), ("2024-01-05", 30.0), ("2024-01-06", 0.0)])
    );
}

#[laravel::test]
async fn the_aggregate_method_takes_an_aggregate_value() {
    let app = seeded().await;
    let (start, end) = year_2024();

    let values = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .between(start, end)
                .per_year()
                .aggregate("amount", Aggregate::Sum)
                .await
        })
        .await
        .unwrap();

    assert_eq!(pairs(values), expected(&[("2024", 72.0)]));
}

#[laravel::test]
async fn averages_keep_their_fraction() {
    let app = seeded().await;
    let (start, end) = year_2024();

    let values = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .between(start, end)
                .per_year()
                .average("amount")
                .await
        })
        .await
        .unwrap();

    assert_eq!(pairs(values), expected(&[("2024", 14.4)]));

    let values = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .between(ts("2024-01-01T00:00:00Z"), ts("2024-01-31T23:59:59Z"))
                .per_month()
                .average("amount")
                .await
        })
        .await
        .unwrap();

    assert_eq!(pairs(values), expected(&[("2024-01", 20.0)]));

    let values = app
        .scope(async || {
            Trend::query(db::table("orders").filter(col("amount").lt(30)))
                .between(ts("2024-01-01T00:00:00Z"), ts("2024-01-31T23:59:59Z"))
                .per_month()
                .average("amount")
                .await
        })
        .await
        .unwrap();

    assert_eq!(pairs(values), expected(&[("2024-01", 15.0)]));
}

#[laravel::test]
async fn count_column_skips_nulls() {
    let app = seeded().await;
    let (start, end) = year_2024();

    let values = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .between(start, end)
                .per_year()
                .count_column("note")
                .await
        })
        .await
        .unwrap();

    assert_eq!(pairs(values), expected(&[("2024", 2.0)]));
}

#[laravel::test]
async fn the_range_includes_both_ends() {
    let app = seeded().await;

    let values = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .between(ts("2023-12-31T23:59:59Z"), ts("2024-03-31T23:59:59Z"))
                .per_month()
                .count()
                .await
        })
        .await
        .unwrap();

    assert_eq!(
        pairs(values),
        expected(&[("2023-12", 1.0), ("2024-01", 3.0), ("2024-02", 0.0), ("2024-03", 2.0)])
    );
}

#[laravel::test]
async fn a_range_without_rows_is_all_zeros() {
    let app = seeded().await;

    let values = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .between(ts("2022-01-01T00:00:00Z"), ts("2022-01-03T23:59:59Z"))
                .per_day()
                .count()
                .await
        })
        .await
        .unwrap();

    assert_eq!(
        pairs(values),
        expected(&[("2022-01-01", 0.0), ("2022-01-02", 0.0), ("2022-01-03", 0.0)])
    );
}

#[laravel::test]
async fn per_hour_and_per_minute_use_the_php_labels() {
    let app = seeded().await;

    let hours = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .between(ts("2024-01-05T09:00:00Z"), ts("2024-01-05T11:59:59Z"))
                .per_hour()
                .count()
                .await
        })
        .await
        .unwrap();
    assert_eq!(
        pairs(hours),
        expected(&[
            ("2024-01-05 09:00", 0.0),
            ("2024-01-05 10:00", 1.0),
            ("2024-01-05 11:00", 0.0)
        ])
    );

    let minutes = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .between(ts("2024-01-05T18:29:00Z"), ts("2024-01-05T18:31:00Z"))
                .per_minute()
                .count()
                .await
        })
        .await
        .unwrap();
    assert_eq!(
        pairs(minutes),
        expected(&[
            ("2024-01-05 18:29:00", 0.0),
            ("2024-01-05 18:30:00", 1.0),
            ("2024-01-05 18:31:00", 0.0)
        ])
    );
}

#[laravel::test]
async fn per_week_groups_monday_weeks() {
    // 2024-01-01 is a Monday, so SQLite's `%W` and the ISO week agree for 2024.
    let app = seeded().await;

    let values = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .between(ts("2024-01-01T00:00:00Z"), ts("2024-01-28T23:59:59Z"))
                .per_week()
                .count()
                .await
        })
        .await
        .unwrap();

    assert_eq!(
        pairs(values),
        expected(&[("2024-01", 2.0), ("2024-02", 0.0), ("2024-03", 1.0), ("2024-04", 0.0)])
    );
}

#[laravel::test]
async fn per_year_groups_by_calendar_year() {
    let app = seeded().await;

    let values = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .between(ts("2023-01-01T00:00:00Z"), ts("2025-12-31T23:59:59Z"))
                .per_year()
                .sum("amount")
                .await
        })
        .await
        .unwrap();

    assert_eq!(
        pairs(values),
        expected(&[("2023", 1000.0), ("2024", 72.0), ("2025", 2000.0)])
    );
}

#[laravel::test]
async fn a_custom_date_column_takes_wall_clock_bounds() {
    let app = seeded().await;

    app.scope(async || {
        db::table("orders")
            .filter(col("amount").eq(10))
            .update(db::values! { shipped_at: date(2024, 2, 2).at(8, 0, 0, 0) })
            .await?;
        db::table("orders")
            .filter(col("amount").eq(20))
            .update(db::values! { shipped_at: date(2024, 2, 20).at(8, 0, 0, 0) })
            .await?;

        Ok::<_, laravel::Error>(())
    })
    .await
    .unwrap();

    let values = app
        .scope(async || {
            Trend::model(Order::query())
                .date_column("shipped_at")
                .between(date(2024, 1, 1).at(0, 0, 0, 0), date(2024, 3, 31).at(23, 59, 59, 0))
                .per_month()
                .count()
                .await
        })
        .await
        .unwrap();

    assert_eq!(
        pairs(values),
        expected(&[("2024-01", 0.0), ("2024-02", 2.0), ("2024-03", 0.0)])
    );
}

#[laravel::test]
async fn a_qualified_date_column_works() {
    let app = seeded().await;
    let (start, end) = year_2024();

    let values = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .date_column("orders.created_at")
                .between(start, end)
                .per_year()
                .count()
                .await
        })
        .await
        .unwrap();

    assert_eq!(pairs(values), expected(&[("2024", 5.0)]));
}

#[laravel::test]
async fn the_date_alias_can_clash_with_a_column() {
    let app = seeded().await;
    let (start, end) = year_2024();

    // A column named like the alias would win in GROUP BY on PostgreSQL if the query grouped by alias.
    let values = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .date_alias("status")
                .between(start, end)
                .per_year()
                .count()
                .await
        })
        .await
        .unwrap();

    assert_eq!(pairs(values), expected(&[("2024", 5.0)]));

    let values = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .date_alias("period")
                .between(start, end)
                .per_year()
                .count()
                .await
        })
        .await
        .unwrap();

    assert_eq!(pairs(values), expected(&[("2024", 5.0)]));
}

#[laravel::test]
async fn the_interval_can_be_set_directly() {
    let app = seeded().await;
    let (start, end) = year_2024();

    let values = app
        .scope(async || {
            Trend::query(db::table("orders"))
                .between(start, end)
                .interval(Interval::Year)
                .count()
                .await
        })
        .await
        .unwrap();

    assert_eq!(pairs(values), expected(&[("2024", 5.0)]));
}

#[laravel::test]
async fn a_missing_range_or_interval_is_an_error() {
    let app = seeded().await;
    let (start, end) = year_2024();

    let (no_range, no_interval) = app
        .scope(async || {
            Ok::<_, laravel::Error>((
                Trend::query(db::table("orders")).per_day().count().await,
                Trend::query(db::table("orders")).between(start, end).count().await,
            ))
        })
        .await
        .unwrap();

    assert!(matches!(no_range, Err(Error::MissingRange)));
    assert!(matches!(no_interval, Err(Error::MissingInterval)));
}

#[laravel::test]
async fn columns_that_are_not_identifiers_are_refused_before_any_sql_runs() {
    let app = seeded().await;
    let (start, end) = year_2024();

    let results = app
        .scope(async || {
            let trend = Trend::query(db::table("orders")).between(start, end).per_day();

            Ok::<_, laravel::Error>((
                trend.sum("amount) from orders; --").await,
                trend.clone().date_column("created_at'); --").count().await,
                trend.clone().date_alias("d, 1 as e").count().await,
                trend.sum("*").await,
            ))
        })
        .await
        .unwrap();

    assert!(matches!(results.0, Err(Error::InvalidColumn(_))));
    assert!(matches!(results.1, Err(Error::InvalidColumn(_))));
    assert!(matches!(results.2, Err(Error::InvalidColumn(_))));
    assert!(matches!(results.3, Err(Error::InvalidColumn(_))));
}

#[laravel::test]
async fn a_range_with_too_many_periods_is_refused_before_the_query() {
    let app = seeded().await;

    let result = app
        .scope(async || {
            Ok::<_, laravel::Error>(
                Trend::query(db::table("orders"))
                    .between(ts("1990-01-01T00:00:00Z"), ts("2030-01-01T00:00:00Z"))
                    .per_minute()
                    .count()
                    .await,
            )
        })
        .await
        .unwrap();

    assert!(matches!(result, Err(Error::TooManyPeriods { .. })));
}

#[laravel::test]
async fn a_database_error_is_reported_as_a_database_error() {
    let app = seeded().await;
    let (start, end) = year_2024();

    let result = app
        .scope(async || {
            Ok::<_, laravel::Error>(
                Trend::query(db::table("missing_table"))
                    .between(start, end)
                    .per_day()
                    .count()
                    .await,
            )
        })
        .await
        .unwrap();

    assert!(matches!(result, Err(Error::Database(_))));
}

#[laravel::test]
async fn the_error_converts_into_a_framework_error() {
    let error = laravel::Error::new(500, Error::MissingRange);

    assert_eq!(error.status(), 500);
}
