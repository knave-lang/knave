use std::rc::Rc;

use super::declaring_structs::DeclaringStructs;
use crate::core::{BindingArena, BindingId, FieldLabel};
use crate::diagnostic::{Diagnostic, SimilarName};
use crate::source::Span;
use crate::types::declarations::{Declarations, TypeDeclarations};
use crate::types::problems::PrivateFieldProblems;
use crate::types::structs::StructDefinition;

pub(in crate::types) struct FieldVisibility<'c> {
    types: &'c TypeDeclarations,
    bindings: &'c BindingArena,
}

impl<'c> FieldVisibility<'c> {
    pub(in crate::types) fn new(
        declarations: &'c Declarations,
        bindings: &'c BindingArena,
    ) -> Self {
        Self {
            types: declarations.types(),
            bindings,
        }
    }

    pub(in crate::types) fn refusal(
        &self,
        owner: BindingId,
        labels: &[&FieldLabel],
    ) -> Option<Diagnostic> {
        let module = self.types.private_structs.defining_module(owner)?;
        let hidden: Vec<&FieldLabel> = (labels.iter().copied())
            .filter(|label| self.hides(owner, label))
            .collect();
        let (first, others) = hidden.split_first()?;
        let owner = self.bindings.get(owner).name();
        Some(PrivateFieldProblems::new(owner, module).private(first, others))
    }

    pub(in crate::types) fn refusal_at(
        &self,
        refused_at: Span,
        owner: BindingId,
        labels: &[&FieldLabel],
    ) -> Option<Diagnostic> {
        let module = self.types.private_structs.defining_module(owner)?;
        let (first, others) = labels.split_first()?;
        let owner = self.bindings.get(owner).name();
        let problems = PrivateFieldProblems::new(owner, module);
        Some(if refused_at == first.span {
            problems.private(first, others)
        } else {
            problems.passed(refused_at, first, others)
        })
    }

    fn hides(&self, owner: BindingId, label: &FieldLabel) -> bool {
        let definition = self.types.structs.get(owner);
        definition.is_some_and(|definition| definition.field(&label.name).is_some())
            && self.types.private_structs.hide(owner, label)
    }

    pub(in crate::types) fn refusal_of_hidden_declarer(
        &self,
        labels: &[&FieldLabel],
    ) -> Option<Diagnostic> {
        let declarer = DeclaringStructs::of(self.types, labels).first_hidden()?;
        self.refusal(declarer, labels)
    }

    pub(in crate::types) fn closest_field_of(
        &self,
        owner: BindingId,
        label: &FieldLabel,
    ) -> Option<Rc<str>> {
        let definition = self.types.structs.get(owner)?;
        let names: Vec<Rc<str>> = self.seen_fields(owner, definition, label).collect();
        SimilarName::closest(&label.name, &names)
    }

    pub(in crate::types) fn closest_field(&self, label: &FieldLabel) -> Option<Rc<str>> {
        let names: Vec<Rc<str>> = (self.types.structs.iter())
            .flat_map(|(owner, definition)| self.seen_fields(owner, definition, label))
            .collect();
        SimilarName::closest(&label.name, &names)
    }

    fn seen_fields<'f>(
        &self,
        owner: BindingId,
        definition: &'f StructDefinition,
        label: &FieldLabel,
    ) -> impl Iterator<Item = Rc<str>> + use<'f> {
        let shown = !self.types.private_structs.hide(owner, label);
        (definition.fields.iter())
            .filter(move |_| shown)
            .map(|(name, _)| Rc::clone(name))
    }
}
