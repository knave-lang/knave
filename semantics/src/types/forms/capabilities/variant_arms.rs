use crate::core::BindingId;
use crate::types::patterns::VariantArmReference;

pub(in crate::types) trait VariantArms {
    fn variant_arm(&self, binding: BindingId) -> Option<VariantArmReference>;
}
