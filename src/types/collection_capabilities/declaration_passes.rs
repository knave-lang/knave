use crate::core::{CoreModule, RustTraitDeclaration};
use crate::diagnostic::Diagnostic;
use crate::types::reached_traits::ReachedTraits;
use crate::types::trait_claim_check::TraitClaimCheck;

pub(in crate::types) trait DeclarationPasses {
    fn record_projections(&mut self, modules: &[CoreModule]);
    fn collect_rust_trait(
        &mut self,
        declaration: &RustTraitDeclaration,
        reached: &ReachedTraits,
    ) -> Result<(), Diagnostic>;
    fn share_projections(&mut self);
    fn report_written_projections(&mut self);
    fn record_structural_traits(&mut self, modules: &[CoreModule]);
    fn register_derived_traits(&mut self, modules: &[CoreModule]);
    fn trait_claim_check(&self) -> TraitClaimCheck<'_>;
}
