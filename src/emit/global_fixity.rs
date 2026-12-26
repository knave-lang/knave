use super::called_templates::CalledTemplates;
use super::fixed_result_call::FixedResultCall;
use super::fixity::Fixity;
use super::generic_callees::GenericCallees;
use crate::core::{BindingId, ParsedTemplate};
use crate::types::Type;

pub(super) struct GlobalFixity<'a> {
    callees: &'a GenericCallees<'a>,
}

impl<'a> GlobalFixity<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>) -> Self {
        Self { callees }
    }

    pub(super) fn of(&self, binding: BindingId, ty: &Type) -> Fixity {
        if self.callees.result_only().get(binding).is_some() {
            Fixity::OpenCall
        } else if self.belongs_to_a_trait(binding)
            || self.declares_type_parameters(binding)
            || self.hides_its_type(binding, ty)
        {
            Fixity::Unfixed
        } else {
            Fixity::Evident
        }
    }

    fn belongs_to_a_trait(&self, binding: BindingId) -> bool {
        let traits = self.callees.program().declarations.traits();
        traits.methods().get(&binding).is_some()
    }

    fn declares_type_parameters(&self, binding: BindingId) -> bool {
        (self.callees.plan().definition(binding))
            .is_some_and(|definition| !definition.scheme.params.is_empty())
    }

    fn hides_its_type(&self, binding: BindingId, ty: &Type) -> bool {
        (CalledTemplates::new(self.callees.program(), self.callees.plan()))
            .of_definition(binding, ty)
            .is_some_and(|template| !Self::shows_its_type(&template.template))
    }

    pub(super) fn shows_its_type(template: &str) -> bool {
        FixedResultCall::is_whole(template)
            || ParsedTemplate::parse(template)
                .is_ok_and(|parsed| parsed.named_type_parameters().next().is_some())
    }
}
