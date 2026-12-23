//! `loom history`: historial de temas aplicados.

use crate::output::Out;
use loom_core::error::{LoomError, Result};
use loom_core::store::{HistoryEntry, HistoryOrigin, Store};
use serde_json::{json, Value};

pub(crate) fn history_command(out: &Out, store: &Store) -> Result<()> {
    let entries = store.history();
    if out.json {
        let mut rows = Vec::new();
        for entry in &entries {
            rows.push(json!({
                "timestamp": entry.timestamp,
                "date": format_timestamp(entry.timestamp),
                "name": entry.name,
                "origin": serde_json::to_value(&entry.origin)
                    .map_err(|error| LoomError::Serialization(error.to_string()))?,
            }));
        }
        return out.json(&Value::Array(rows));
    }
    if entries.is_empty() {
        out.data("sin historial");
        return Ok(());
    }
    for entry in &entries {
        out.data(format!(
            "{}  {:<24}  {}",
            format_timestamp(entry.timestamp),
            entry.name,
            origin_label(entry)
        ));
    }
    Ok(())
}

fn origin_label(entry: &HistoryEntry) -> &'static str {
    match entry.origin {
        HistoryOrigin::Tinty { .. } => "tinty",
        HistoryOrigin::Palette { .. } => "paleta",
        HistoryOrigin::Desktop { .. } => "paleta + fondo",
    }
}

pub(crate) fn format_timestamp(timestamp: u64) -> String {
    let days = (timestamp / 86_400) as i64;
    let seconds = timestamp % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        seconds / 3600,
        (seconds % 3600) / 60,
        seconds % 60
    )
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    (year + i64::from(month <= 2), month as u32, day as u32)
}
