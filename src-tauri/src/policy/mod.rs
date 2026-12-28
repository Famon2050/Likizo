use chrono::{Datelike, NaiveDate, Weekday};
use serde::Serialize;

#[derive(Serialize)]
pub struct ValidationResult {
    pub status: String, // "pass", "warn", "fail"
    pub message: String,
}

#[derive(Serialize)]
pub struct ApplicationPreview {
    pub days_deducted: f64,
    pub checks: Vec<ValidationResult>,
}

pub fn is_weekend(d: NaiveDate) -> bool {
    matches!(d.weekday(), Weekday::Sat | Weekday::Sun)
}

/// Number of public holidays inside the range that fall on a working weekday.
pub fn count_weekday_holidays(start: NaiveDate, end: NaiveDate, holidays: &[NaiveDate]) -> usize {
    let mut seen: Vec<NaiveDate> = holidays.iter().copied().filter(|h| *h >= start && *h <= end && !is_weekend(*h)).collect();
    seen.sort();
    seen.dedup();
    seen.len()
}

/// Working days between two dates (inclusive), skipping weekends and public holidays.
pub fn calculate_deductible_days(start_date: NaiveDate, end_date: NaiveDate, holidays: &[NaiveDate]) -> f64 {
    if end_date < start_date { return 0.0; }
    let mut days = 0.0;
    let mut current = start_date;
    loop {
        if !is_weekend(current) && !holidays.contains(&current) { days += 1.0; }
        match current.succ_opt() {
            Some(next) if next <= end_date => current = next,
            _ => break,
        }
    }
    days
}
