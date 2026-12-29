use std::fmt;

use super::footprint_measure::FootprintMeasure;

pub struct FootprintRow {
    measure: FootprintMeasure,
    amount: f64,
}

impl FootprintRow {
    pub fn new(measure: FootprintMeasure, amount: f64) -> Self {
        Self { measure, amount }
    }

    pub fn is_of(&self, measure: &FootprintMeasure) -> bool {
        self.measure == *measure
    }

    pub fn meets_target(&self) -> bool {
        self.measure.is_met_by(self.amount)
    }

    pub fn cells(&self) -> Vec<String> {
        let result = match self.meets_target() {
            true => "met",
            false => "missed",
        };
        vec![
            self.measure.name().to_string(),
            self.measure.conditions().to_string(),
            self.measure.written(self.amount),
            self.measure.written_target(),
            result.to_string(),
        ]
    }
}

impl fmt::Display for FootprintRow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: {}, over the target of {}",
            self.measure.name(),
            self.measure.written(self.amount),
            self.measure.written_target()
        )
    }
}
