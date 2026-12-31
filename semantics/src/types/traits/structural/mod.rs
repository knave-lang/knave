#[allow(clippy::module_inception)]
mod structural;
mod structural_trait;
mod structural_use_records;
mod structural_uses;

pub(in crate::types) use structural::StructuralTraitPass;
pub use structural_trait::StructuralTrait;
pub(in crate::types) use structural_use_records::StructuralUseRecords;
pub(in crate::types) use structural_uses::ImplBoundUse;
pub use structural_uses::{StructuralUse, StructuralUses};
