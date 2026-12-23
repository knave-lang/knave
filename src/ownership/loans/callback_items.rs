use super::holdings::Holdings;
use super::item_reads::ItemReads;
use super::layer_changes::LayerChanges;

pub struct CallbackItems {
    reads: ItemReads,
    captured: Holdings,
}

impl CallbackItems {
    pub fn new(reads: ItemReads, captured: Holdings) -> Self {
        Self { reads, captured }
    }

    pub fn of(&self, item: &Holdings, changes: &mut LayerChanges<'_>) -> Holdings {
        self.reads.of(item, changes).merged(self.captured.clone())
    }
}

impl From<ItemReads> for CallbackItems {
    fn from(reads: ItemReads) -> Self {
        Self::new(reads, Holdings::default())
    }
}
