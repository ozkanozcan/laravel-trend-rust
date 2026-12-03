//! The framework-independent core: periods, labels, gap filling and the database date expressions.

use jiff::civil::{DateTime, date};
use laravel_trend::{Dialect, Error, Interval, MAX_PERIODS, TrendValue, fill_missing, is_identifier_path};

const ALL: [Interval; 6] = [
    Interval::Minute,
    Interval::Hour,
    Interval::Day,
    Interval::Week,
    Interval::Month,
    Interval::Year,
];

fn at(year: i16, month: i8, day: i8, hour: i8, minute: i8, second: i8) -> DateTime {
    date(year, month, day).at(hour, minute, second, 0)
}

fn labels(interval: Interval, start: DateTime, end: DateTime) -> Vec<String> {
    interval.labels(start, end).unwrap()
}

#[test]
fn labels_use_the_php_formats() {
    let moment = at(2024, 3, 9, 7, 5, 42);

    assert_eq!(Interval::Minute.format(moment), "2024-03-09 07:05:00");
    assert_eq!(Interval::Hour.format(moment), "2024-03-09 07:00");
    assert_eq!(Interval::Day.format(moment), "2024-03-09");
    assert_eq!(Interval::Week.format(moment), "2024-10");
    assert_eq!(Interval::Month.format(moment), "2024-03");
    assert_eq!(Interval::Year.format(moment), "2024");
}

#[test]
fn the_week_label_is_the_calendar_year_and_the_iso_week_like_php() {
    // PHP `Y-W`: 2024-12-30 is ISO week 1 of 2025, and PHP prints the calendar year 2024.
    assert_eq!(Interval::Week.format(at(2024, 12, 30, 0, 0, 0)), "2024-01");
    // 2021-01-01 is ISO week 53 of 2020, printed with 2021.
    assert_eq!(Interval::Week.format(at(2021, 1, 1, 0, 0, 0)), "2021-53");
    assert_eq!(Interval::Week.format(at(2024, 1, 1, 0, 0, 0)), "2024-01");
    assert_eq!(Interval::Week.format(at(2026, 1, 5, 0, 0, 0)), "2026-02");
}

#[test]
fn labels_pad_short_years() {
    assert_eq!(Interval::Year.format(at(987, 1, 1, 0, 0, 0)), "0987");
    assert_eq!(Interval::Day.format(at(987, 1, 2, 0, 0, 0)), "0987-01-02");
}

#[test]
fn interval_names_round_trip() {
    for interval in ALL {
        assert_eq!(interval.as_str().parse::<Interval>().unwrap(), interval);
        assert_eq!(interval.to_string(), interval.as_str());
    }

    assert!(matches!("fortnight".parse::<Interval>(), Err(Error::InvalidInterval(name)) if name == "fortnight"));
    assert!("Day".parse::<Interval>().is_err());
}

#[test]
fn periods_start_at_the_beginning_of_the_period() {
    let moment = at(2024, 5, 15, 13, 45, 30); // a Wednesday

    assert_eq!(Interval::Minute.start_of_period(moment), at(2024, 5, 15, 13, 45, 0));
    assert_eq!(Interval::Hour.start_of_period(moment), at(2024, 5, 15, 13, 0, 0));
    assert_eq!(Interval::Day.start_of_period(moment), at(2024, 5, 15, 0, 0, 0));
    assert_eq!(Interval::Week.start_of_period(moment), at(2024, 5, 13, 0, 0, 0));
    assert_eq!(Interval::Month.start_of_period(moment), at(2024, 5, 1, 0, 0, 0));
    assert_eq!(Interval::Year.start_of_period(moment), at(2024, 1, 1, 0, 0, 0));
}

#[test]
fn a_week_starts_on_monday_and_a_monday_starts_itself() {
    assert_eq!(
        Interval::Week.start_of_period(at(2024, 12, 29, 10, 0, 0)), // Sunday
        at(2024, 12, 23, 0, 0, 0)
    );
    assert_eq!(
        Interval::Week.start_of_period(at(2024, 12, 30, 10, 0, 0)), // Monday
        at(2024, 12, 30, 0, 0, 0)
    );
}

#[test]
fn a_year_of_months_has_twelve_labels() {
    let months = labels(Interval::Month, at(2024, 1, 1, 0, 0, 0), at(2024, 12, 31, 23, 59, 59));

    assert_eq!(months.len(), 12);
    assert_eq!(months.first().unwrap(), "2024-01");
    assert_eq!(months.last().unwrap(), "2024-12");
}

#[test]
fn leap_years_have_a_february_29th() {
    let leap = labels(Interval::Day, at(2024, 2, 27, 0, 0, 0), at(2024, 3, 1, 0, 0, 0));
    assert_eq!(leap, ["2024-02-27", "2024-02-28", "2024-02-29", "2024-03-01"]);

    let common = labels(Interval::Day, at(2023, 2, 27, 0, 0, 0), at(2023, 3, 1, 0, 0, 0));
    assert_eq!(common, ["2023-02-27", "2023-02-28", "2023-03-01"]);

    assert_eq!(
        labels(Interval::Day, at(2024, 1, 1, 0, 0, 0), at(2024, 12, 31, 0, 0, 0)).len(),
        366
    );
    assert_eq!(
        labels(Interval::Day, at(2023, 1, 1, 0, 0, 0), at(2023, 12, 31, 0, 0, 0)).len(),
        365
    );
}

#[test]
fn month_steps_do_not_overflow_at_the_end_of_a_month() {
    // Carbon's Jan 31 + 1 month is March; here every month appears exactly once.
    let months = labels(Interval::Month, at(2024, 1, 31, 12, 0, 0), at(2024, 5, 31, 12, 0, 0));

    assert_eq!(months, ["2024-01", "2024-02", "2024-03", "2024-04", "2024-05"]);
}

#[test]
fn ranges_cross_year_boundaries() {
    assert_eq!(
        labels(Interval::Month, at(2023, 11, 10, 0, 0, 0), at(2024, 2, 5, 0, 0, 0)),
        ["2023-11", "2023-12", "2024-01", "2024-02"]
    );
    assert_eq!(
        labels(Interval::Year, at(2021, 6, 1, 0, 0, 0), at(2024, 1, 1, 0, 0, 0)),
        ["2021", "2022", "2023", "2024"]
    );
    assert_eq!(
        labels(Interval::Hour, at(2023, 12, 31, 22, 30, 0), at(2024, 1, 1, 1, 0, 0)),
        [
            "2023-12-31 22:00",
            "2023-12-31 23:00",
            "2024-01-01 00:00",
            "2024-01-01 01:00"
        ]
    );
    assert_eq!(
        labels(Interval::Minute, at(2023, 12, 31, 23, 58, 10), at(2024, 1, 1, 0, 1, 0)),
        [
            "2023-12-31 23:58:00",
            "2023-12-31 23:59:00",
            "2024-01-01 00:00:00",
            "2024-01-01 00:01:00"
        ]
    );
}

#[test]
fn weeks_step_by_seven_days_across_the_new_year() {
    assert_eq!(
        labels(Interval::Week, at(2024, 12, 16, 0, 0, 0), at(2025, 1, 8, 0, 0, 0)),
        ["2024-51", "2024-52", "2024-01", "2025-02"]
    );
}

#[test]
fn a_partial_last_period_is_included() {
    // The PHP package would stop at March 15th and leave March out.
    let months = labels(Interval::Month, at(2024, 1, 15, 0, 0, 0), at(2024, 3, 10, 0, 0, 0));

    assert_eq!(months, ["2024-01", "2024-02", "2024-03"]);
}

#[test]
fn a_single_instant_is_one_period() {
    for interval in ALL {
        let moment = at(2024, 5, 15, 13, 45, 30);
        assert_eq!(interval.periods(moment, moment).unwrap().len(), 1);
    }
}

#[test]
fn an_end_before_the_start_gives_no_periods() {
    let periods = Interval::Day
        .periods(at(2024, 5, 15, 0, 0, 0), at(2024, 5, 14, 23, 59, 59))
        .unwrap();

    assert!(periods.is_empty());
}

#[test]
fn too_many_periods_are_refused() {
    let result = Interval::Minute.periods(at(2000, 1, 1, 0, 0, 0), at(2020, 1, 1, 0, 0, 0));

    assert!(matches!(result, Err(Error::TooManyPeriods { limit }) if limit == MAX_PERIODS));
}

#[test]
fn the_last_representable_period_does_not_fail() {
    let periods = Interval::Year
        .periods(at(9998, 1, 1, 0, 0, 0), at(9999, 12, 31, 23, 59, 59))
        .unwrap();

    assert_eq!(periods.len(), 2);
}

#[test]
fn empty_results_are_filled_with_zeros() {
    let values = fill_missing([], Interval::Month, at(2024, 1, 1, 0, 0, 0), at(2024, 3, 31, 0, 0, 0)).unwrap();

    assert_eq!(
        values,
        [
            TrendValue::new("2024-01", 0.0),
            TrendValue::new("2024-02", 0.0),
            TrendValue::new("2024-03", 0.0)
        ]
    );
}

#[test]
fn rows_win_over_placeholders_and_the_result_is_sorted() {
    let rows = [TrendValue::new("2024-04", 7.5), TrendValue::new("2024-02", 3.0)];

    let values = fill_missing(rows, Interval::Month, at(2024, 1, 1, 0, 0, 0), at(2024, 5, 1, 0, 0, 0)).unwrap();

    assert_eq!(
        values,
        [
            TrendValue::new("2024-01", 0.0),
            TrendValue::new("2024-02", 3.0),
            TrendValue::new("2024-03", 0.0),
            TrendValue::new("2024-04", 7.5),
            TrendValue::new("2024-05", 0.0)
        ]
    );
}

#[test]
fn only_the_first_row_of_a_label_is_kept() {
    let rows = [TrendValue::new("2024-01", 1.0), TrendValue::new("2024-01", 9.0)];

    let values = fill_missing(rows, Interval::Month, at(2024, 1, 1, 0, 0, 0), at(2024, 1, 31, 0, 0, 0)).unwrap();

    assert_eq!(values, [TrendValue::new("2024-01", 1.0)]);
}

#[test]
fn rows_outside_the_periods_are_kept() {
    // The database already limited the rows to the range; the merge never drops one.
    let rows = [TrendValue::new("2023-12", 4.0)];

    let values = fill_missing(rows, Interval::Month, at(2024, 1, 1, 0, 0, 0), at(2024, 1, 31, 0, 0, 0)).unwrap();

    assert_eq!(
        values,
        [TrendValue::new("2023-12", 4.0), TrendValue::new("2024-01", 0.0)]
    );
}

#[test]
fn an_inverted_range_keeps_the_rows_and_adds_nothing() {
    let rows = [TrendValue::new("2024-01-02", 2.0)];

    let values = fill_missing(rows, Interval::Day, at(2024, 2, 1, 0, 0, 0), at(2024, 1, 1, 0, 0, 0)).unwrap();

    assert_eq!(values, [TrendValue::new("2024-01-02", 2.0)]);
}

#[test]
fn sqlite_expressions_match_the_php_adapter() {
    let sqlite = |interval| Dialect::Sqlite.expression("created_at", interval);

    assert_eq!(sqlite(Interval::Minute), "strftime('%Y-%m-%d %H:%M:00', created_at)");
    assert_eq!(sqlite(Interval::Hour), "strftime('%Y-%m-%d %H:00', created_at)");
    assert_eq!(sqlite(Interval::Day), "strftime('%Y-%m-%d', created_at)");
    assert_eq!(sqlite(Interval::Week), "strftime('%Y-%W', created_at)");
    assert_eq!(sqlite(Interval::Month), "strftime('%Y-%m', created_at)");
    assert_eq!(sqlite(Interval::Year), "strftime('%Y', created_at)");
}

#[test]
fn mysql_expressions_match_the_php_adapter() {
    let mysql = |interval| Dialect::MySql.expression("created_at", interval);

    assert_eq!(mysql(Interval::Minute), "date_format(created_at, '%Y-%m-%d %H:%i:00')");
    assert_eq!(mysql(Interval::Hour), "date_format(created_at, '%Y-%m-%d %H:00')");
    assert_eq!(mysql(Interval::Day), "date_format(created_at, '%Y-%m-%d')");
    assert_eq!(mysql(Interval::Week), "date_format(created_at, '%Y-%u')");
    assert_eq!(mysql(Interval::Month), "date_format(created_at, '%Y-%m')");
    assert_eq!(mysql(Interval::Year), "date_format(created_at, '%Y')");
}

#[test]
fn postgres_expressions_match_the_php_adapter_except_for_the_hour() {
    let postgres = |interval| Dialect::Postgres.expression("created_at", interval);

    assert_eq!(
        postgres(Interval::Minute),
        "to_char(created_at, 'YYYY-MM-DD HH24:MI:00')"
    );
    // PHP has 'YYYY-MM-DD HH24:00:00', which never equals its own `Y-m-d H:00` label.
    assert_eq!(postgres(Interval::Hour), "to_char(created_at, 'YYYY-MM-DD HH24:00')");
    assert_eq!(postgres(Interval::Day), "to_char(created_at, 'YYYY-MM-DD')");
    assert_eq!(postgres(Interval::Week), "to_char(created_at, 'IYYY-IW')");
    assert_eq!(postgres(Interval::Month), "to_char(created_at, 'YYYY-MM')");
    assert_eq!(postgres(Interval::Year), "to_char(created_at, 'YYYY')");
}

#[test]
fn columns_are_validated_and_quoted_per_dialect() {
    assert_eq!(Dialect::Sqlite.quote("created_at").as_deref(), Some("\"created_at\""));
    assert_eq!(
        Dialect::Postgres.quote("orders.paid_at").as_deref(),
        Some("\"orders\".\"paid_at\"")
    );
    assert_eq!(
        Dialect::MySql.quote("orders.paid_at").as_deref(),
        Some("`orders`.`paid_at`")
    );

    for bad in [
        "",
        "a b",
        "a;drop table x",
        "a\"b",
        "1abc",
        "a..b",
        "a.b.c.d",
        "created_at)--",
        "*",
        "a.",
        ".a",
    ] {
        assert!(!is_identifier_path(bad), "{bad}");
        assert_eq!(Dialect::Sqlite.quote(bad), None, "{bad}");
    }
}

#[test]
fn the_dialect_names_are_the_laravel_driver_names() {
    assert_eq!(Dialect::Sqlite.to_string(), "sqlite");
    assert_eq!(Dialect::MySql.to_string(), "mysql");
    assert_eq!(Dialect::Postgres.to_string(), "pgsql");
}
