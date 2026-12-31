use serde_json::{Map, Value};

use crate::bench::results::Counters;

pub struct CounterReport;

impl CounterReport {
    pub const FLAG: &'static str = "--counters";

    pub fn read(stderr: &str) -> Option<Counters> {
        let report: Map<String, Value> = serde_json::from_str(stderr.lines().last()?).ok()?;
        report
            .into_iter()
            .map(|(counter, value)| Some((counter, value.as_u64()?)))
            .collect()
    }
}
