use super::holdings::Holdings;
use crate::core::BindingId;

pub struct StoredHoldings {
    pub target: BindingId,
    pub held: Holdings,
}
