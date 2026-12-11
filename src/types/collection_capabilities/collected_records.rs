use crate::core::{BindingId, TypeExpr};
use crate::source::Span;
use crate::types::definition_facts::DefinitionFacts;

pub(in crate::types) trait CollectedRecords {
    fn definition_facts(&mut self) -> DefinitionFacts<'_>;
    fn record_signature(&mut self, binding: BindingId, signature: (TypeExpr, Span));
    fn note_trait_argument(&mut self, trait_binding: BindingId);
    fn record_copy_trait(&mut self);
}
