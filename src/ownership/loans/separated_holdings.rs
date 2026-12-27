use super::holdings::Holdings;
use super::item_source::ItemSource;

pub struct SeparatedHoldings {
    pub held: Holdings,
    pub lent: Holdings,
    pub source: ItemSource,
}
