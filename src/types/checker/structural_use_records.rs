use super::TypeChecker;
use crate::types::declarations::TraitDeclarations;
use crate::types::structural_use_records::StructuralUseRecords;
use crate::types::structural_uses::{ImplBoundUse, StructuralUse};

impl StructuralUseRecords for TypeChecker {
    fn trait_declarations(&self) -> &TraitDeclarations {
        self.declarations.traits()
    }

    fn record_impl_use(&mut self, used: ImplBoundUse) {
        self.records.structural_uses.record_impl_use(used);
    }

    fn record_recursive_group_use(&mut self, used: StructuralUse) {
        let uses = &mut self.records.structural_uses;
        uses.record(self.schemes.order.recursive_group(), used);
    }

    fn mark_path_clash_reported(&mut self, clash: StructuralUse) -> bool {
        self.records.structural_uses.first_report_of(clash)
    }
}
