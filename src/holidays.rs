// Holiday definitions, calculation, and lookup.
//
// The static HOLIDAY_DEFS constant is generated at build time from
// data/holidays.def and embedded here via include!.

use chrono::{Datelike, Duration, NaiveDate, Weekday};

// ── Holiday definition types (referenced from generated code) ───────────────

#[derive(Debug, Clone)]
pub enum HolidayDef {
    Fixed {
        month: u8,
        day: u8,
        name: &'static str,
    },
    Nth {
        month: u8,
        nth: u8,
        weekday: Weekday,
        name: &'static str,
    },
    Shunbun {
        name: &'static str,
    },
    Shubun {
        name: &'static str,
    },
}

// Include the compile-time generated constant array.
include!(concat!(env!("OUT_DIR"), "/holidays_generated.rs"));

// ── Equinox calculation ─────────────────────────────────────────────────────

/// Day-of-March of the vernal equinox for the given year.
/// Uses the Cabinet Office approximation (valid 1980–2099).
pub fn shunbun_day(year: i32) -> u32 {
    (20.8431 + 0.242194 * (year - 1980) as f64 - ((year - 1980) as f64 / 4.0).floor()) as u32
}

/// Day-of-September of the autumnal equinox for the given year.
pub fn shubun_day(year: i32) -> u32 {
    (23.2488 + 0.242194 * (year - 1980) as f64 - ((year - 1980) as f64 / 4.0).floor()) as u32
}

// ── Resolve a single HolidayDef for a given year ────────────────────────────

fn resolve(def: &HolidayDef, year: i32) -> Option<(NaiveDate, &'static str)> {
    match def {
        HolidayDef::Fixed { month, day, name } => {
            NaiveDate::from_ymd_opt(year, *month as u32, *day as u32).map(|d| (d, *name))
        }
        HolidayDef::Nth {
            month,
            nth,
            weekday,
            name,
        } => {
            // Find the first day of the month, then advance to the right weekday.
            let first = NaiveDate::from_ymd_opt(year, *month as u32, 1)?;
            let first_wd = first.weekday();
            let days_ahead = (*weekday as i64 - first_wd.num_days_from_monday() as i64 + 7) % 7;
            let target = first + Duration::days(days_ahead + 7 * (*nth as i64 - 1));
            if target.month() != *month as u32 {
                return None; // nth occurrence doesn't exist this month
            }
            Some((target, *name))
        }
        HolidayDef::Shunbun { name } => {
            let day = shunbun_day(year);
            NaiveDate::from_ymd_opt(year, 3, day).map(|d| (d, *name))
        }
        HolidayDef::Shubun { name } => {
            let day = shubun_day(year);
            NaiveDate::from_ymd_opt(year, 9, day).map(|d| (d, *name))
        }
    }
}

// ── Public API ───────────────────────────────────────────────────────────────

/// Return a list of (date, name) pairs for all holidays in `year`,
/// including substitute holidays (振替休日) and citizens' holidays (国民の休日).
pub fn holidays_for_year(year: i32) -> Vec<(NaiveDate, String)> {
    // 1. Resolve base holidays
    let mut base: Vec<(NaiveDate, String)> = HOLIDAY_DEFS
        .iter()
        .filter_map(|def| resolve(def, year))
        .map(|(d, n)| (d, n.to_owned()))
        .collect();

    base.sort_by_key(|(d, _)| *d);

    // 2. Substitute holidays (振替休日)
    //    If a holiday falls on Sunday, the next non-holiday weekday becomes a substitute.
    let mut substitutes: Vec<(NaiveDate, String)> = Vec::new();
    for (date, _name) in &base {
        if date.weekday() == Weekday::Sun {
            let mut candidate = *date + Duration::days(1);
            while is_holiday_in(&candidate, &base) || is_holiday_in(&candidate, &substitutes) {
                candidate += Duration::days(1);
            }
            substitutes.push((candidate, "振替休日".to_owned()));
        }
    }

    // 3. Citizens' holiday (国民の休日)
    //    A weekday sandwiched between two holidays (one of which may be the Sunday-origin
    //    substitute) is itself a holiday.
    let mut all = base;
    all.extend(substitutes);
    all.sort_by_key(|(d, _)| *d);
    all.dedup_by_key(|(d, _)| *d);

    let dates: Vec<NaiveDate> = all.iter().map(|(d, _)| *d).collect();
    let mut citizens: Vec<(NaiveDate, String)> = Vec::new();
    for i in 0..dates.len().saturating_sub(1) {
        let a = dates[i];
        let b = dates[i + 1];
        if b - a == Duration::days(2) {
            let mid = a + Duration::days(1);
            if mid.weekday() != Weekday::Sun && mid.weekday() != Weekday::Sat {
                citizens.push((mid, "国民の休日".to_owned()));
            }
        }
    }

    all.extend(citizens);
    all.sort_by_key(|(d, _)| *d);
    all.dedup_by_key(|(d, _)| *d);
    all
}

fn is_holiday_in(date: &NaiveDate, list: &[(NaiveDate, String)]) -> bool {
    list.iter().any(|(d, _)| d == date)
}


