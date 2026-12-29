use super::fill::Fill;
use super::replaced_values::ReplacedValues;
use super::value_events::ValueEvents;

#[derive(Default)]
pub struct ValueDrops {
    pub events: ValueEvents,
    pub replaced: ReplacedValues,
}

impl ValueDrops {
    pub fn record_fill(&mut self, fill: Fill) {
        self.events.record_fill(fill.holding_no(&self.replaced));
    }
}
