use crate::core::CoreModule;
use crate::types::trait_claim_check::TraitClaimCheck;

pub(in crate::types) trait DeclarationPasses {
    fn report_written_projections(&mut self);
    fn register_derived_traits(&mut self, modules: &[CoreModule]);
    fn trait_claim_check(&self) -> TraitClaimCheck<'_>;
}
