use crate::core::BindingId;
use crate::types::copy::copying_use::CopyingUse;

pub(in crate::types) trait CopyDemands {
    fn copying_use(&self, binding: BindingId) -> Option<CopyingUse>;
}
