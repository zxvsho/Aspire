//! `loom doctor`: comprobaciones del entorno.

use crate::output::Out;
use loom_core::doctor;
use loom_core::error::Result;
use loom_core::store::Store;
use loom_core::tinty::Tinty;
use serde_json::json;

pub(crate) fn doctor_command(out: &Out, store: &Store, tinty: &Tinty) -> Result<u8> {
    let report = doctor::run(store, tinty);
    if out.json {
        let checks = report
            .checks
            .iter()
            .map(|check| {
                json!({
                    "name": check.name,
                    "status": check.status.as_str(),
                    "detail": check.detail,
                })
            })
            .collect::<Vec<_>>();
        out.json(&json!({ "checks": checks }))?;
    } else {
        for check in &report.checks {
            out.data(format!(
                "{:<4}  {:<12}  {}",
                check.status.as_str(),
                check.name,
                check.detail
            ));
        }
    }
    Ok(report.exit_code())
}
