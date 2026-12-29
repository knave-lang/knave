use super::holdings::Holdings;
use super::value_events::ValueEvents;

#[derive(Default)]
pub struct ValueDrops {
    pub events: ValueEvents,
    pub read_by_destructors: Holdings,
}

impl ValueDrops {
    pub fn read_by_a_destructor(&mut self, held: &Holdings) {
        self.read_by_destructors =
            std::mem::take(&mut self.read_by_destructors).merged(held.clone());
    }
}
