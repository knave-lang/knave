use crate::core::{BindingId, CoreModule, TypeExpr};
use crate::source::Span;
use crate::types::definition_facts::DefinitionFacts;
use crate::types::reached_traits::ReachedTraits;

pub(in crate::types) trait CollectedRecords {
    fn definition_facts(&mut self) -> DefinitionFacts<'_>;
    fn record_type_arities(&mut self, modules: &[CoreModule]);
    fn record_program_rust_types(&mut self, modules: &[CoreModule]);
    fn record_trait_arguments(&mut self, modules: &[CoreModule], reached: &ReachedTraits);
    fn record_signature(&mut self, binding: BindingId, signature: (TypeExpr, Span));
    fn note_trait_argument(&mut self, trait_binding: BindingId);
    fn record_copy_trait(&mut self);
}
