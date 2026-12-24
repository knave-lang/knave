use rustc_hash::FxHashSet;

use super::holdings::Holdings;
use crate::core::BindingId;

pub enum UnprovenDestination {
    Value(BindingId),
    PastTheFunction,
}

#[derive(Default)]
pub struct OutlivingHoldings {
    returned: Holdings,
    recorded: Vec<(UnprovenDestination, Holdings)>,
}

impl OutlivingHoldings {
    pub fn with_returned(self, returned: Holdings) -> Self {
        Self { returned, ..self }
    }

    pub fn returned(&self) -> &Holdings {
        &self.returned
    }

    pub fn record(&mut self, destination: UnprovenDestination, held: Holdings) {
        self.recorded.push((destination, held));
    }

    pub fn past_the_function(
        &self,
        parameters: &FxHashSet<BindingId>,
    ) -> impl Iterator<Item = &Holdings> {
        (self.recorded.iter())
            .filter(|(destination, _)| match destination {
                UnprovenDestination::Value(target) => parameters.contains(target),
                UnprovenDestination::PastTheFunction => true,
            })
            .map(|(_, held)| held)
            .chain([&self.returned])
    }
}
