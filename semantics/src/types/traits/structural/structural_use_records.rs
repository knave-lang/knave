use super::structural_uses::{ImplBoundUse, StructuralUse};
use crate::types::declarations::TraitDeclarations;

pub(in crate::types) trait StructuralUseRecords {
    fn trait_declarations(&self) -> &TraitDeclarations;
    fn record_impl_use(&mut self, used: ImplBoundUse);
    fn record_recursive_group_use(&mut self, used: StructuralUse);
    fn record_path_clash_and_check_if_first(&mut self, clash: StructuralUse) -> bool;
}
