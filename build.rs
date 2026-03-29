// Build script: compile data/holidays.def into a Rust constant array.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let def_path = Path::new(&manifest_dir).join("data/holidays.def");
    println!("cargo:rerun-if-changed={}", def_path.display());

    let src = fs::read_to_string(&def_path)
        .unwrap_or_else(|e| panic!("Failed to read {}: {e}", def_path.display()));

    let mut entries = String::new();
    let mut count = 0usize;

    for line in src.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.is_empty() {
            continue;
        }

        let entry = match tokens[0].to_uppercase().as_str() {
            "FIXED" => {
                assert!(tokens.len() >= 4, "FIXED requires MM DD name: {tokens:?}");
                let month: u8 = tokens[1].parse().expect("month");
                let day: u8 = tokens[2].parse().expect("day");
                let name = escape_str(&tokens[3..].join(" "));
                format!(
                    "    HolidayDef::Fixed {{ month: {month}, day: {day}, name: \"{name}\" }}"
                )
            }
            "NTH" => {
                assert!(tokens.len() >= 5, "NTH requires MM N WD name: {tokens:?}");
                let month: u8 = tokens[1].parse().expect("month");
                let nth: u8 = tokens[2].parse().expect("nth");
                let wd = weekday_to_rust(tokens[3]);
                let name = escape_str(&tokens[4..].join(" "));
                format!(
                    "    HolidayDef::Nth {{ month: {month}, nth: {nth}, weekday: Weekday::{wd}, name: \"{name}\" }}"
                )
            }
            "SHUNBUN" => {
                let name = escape_str(&tokens[1..].join(" "));
                format!("    HolidayDef::Shunbun {{ name: \"{name}\" }}")
            }
            "SHUBUN" => {
                let name = escape_str(&tokens[1..].join(" "));
                format!("    HolidayDef::Shubun {{ name: \"{name}\" }}")
            }
            other => panic!("Unknown keyword '{other}' in holidays.def"),
        };

        writeln!(entries, "{entry},").unwrap();
        count += 1;
    }

    let out_dir = env::var("OUT_DIR").unwrap();
    let out_path = Path::new(&out_dir).join("holidays_generated.rs");
    let code = format!(
        "// Auto-generated from data/holidays.def — do not edit.\n\
         pub const HOLIDAY_DEFS: [HolidayDef; {count}] = [\n{entries}];\n"
    );
    fs::write(&out_path, code)
        .unwrap_or_else(|e| panic!("Failed to write {}: {e}", out_path.display()));
}

fn weekday_to_rust(s: &str) -> &'static str {
    match s.to_uppercase().as_str() {
        "MON" => "Mon",
        "TUE" => "Tue",
        "WED" => "Wed",
        "THU" => "Thu",
        "FRI" => "Fri",
        "SAT" => "Sat",
        "SUN" => "Sun",
        other => panic!("Unknown weekday '{other}' in holidays.def"),
    }
}

/// Escape a string for safe embedding in a Rust string literal.
fn escape_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}
