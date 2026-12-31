use std::rc::Rc;

use super::fields::field_arguments::FieldArguments;
use super::slot_owner::SlotOwner;
use crate::core::{BindingId, BindingKind};
use crate::types::{
    EnumCases, EnumDefinition, PayloadLabel, PayloadPosition, Type, TypedProgram, WrittenPayloads,
};

#[derive(Clone, Copy)]
pub struct EnumPayloads<'p> {
    program: &'p TypedProgram,
    cases: EnumCases<'p>,
}

impl<'p> EnumPayloads<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            cases: EnumCases::new(program.declarations.types(), &program.bindings),
        }
    }

    pub fn arguments(&self, variant: BindingId, field: usize) -> FieldArguments {
        let payload = self.cases.case(variant).and_then(|(definition, _)| {
            let ty = self.written(variant, field)?;
            Some(FieldArguments::of(&definition.params, ty))
        });
        payload.unwrap_or_default()
    }

    pub fn field(&self, variant: BindingId, field: usize) -> Option<(SlotOwner, &'p Type)> {
        let (_, case) = self.cases.case(variant)?;
        let owner = SlotOwner::Field(self.cases.owner_of(variant)?, PayloadLabel::of(case, field));
        Some((owner, self.written(variant, field)?))
    }

    pub fn converted_case(&self, target: BindingId, error: &Type) -> Option<SlotOwner> {
        let conversions = (self.program.conversions.iter())
            .filter(|conversion| conversion.enum_binding == target);
        let conversion =
            (conversions.clone().find(|known| known.converts(error))).or_else(|| {
                conversions
                    .clone()
                    .find(|known| known.converts_the_text_of(error))
            })?;
        let case = self.enumeration(target)?.variants.get(conversion.variant)?;
        Some(SlotOwner::Field(target, PayloadLabel::of(case, 0)))
    }

    pub fn enumeration(&self, binding: BindingId) -> Option<&'p EnumDefinition> {
        self.cases.enumeration(binding)
    }

    pub fn labeled(&self, binding: BindingId, label: &str) -> Option<&'p Type> {
        self.labels(binding)
            .find(|(_, payload_label, _)| payload_label.as_ref() == label)
            .map(|(_, _, ty)| ty)
    }

    pub fn labels(self, binding: BindingId) -> impl Iterator<Item = (bool, Rc<str>, &'p Type)> {
        let definition = self.enumeration(binding).into_iter();
        let cases = definition.flat_map(|definition| definition.variants.iter().enumerate());
        cases.flat_map(move |(index, case)| {
            let payloads =
                WrittenPayloads::new(self.program.declarations.types()).of(binding, index);
            (payloads.into_iter().enumerate())
                .map(|(field, ty)| (case.is_bare_text(field), PayloadLabel::of(case, field), ty))
        })
    }

    fn written(&self, variant: BindingId, field: usize) -> Option<&'p Type> {
        let BindingKind::Variant(_, info) = self.program.bindings.get(variant).kind() else {
            return None;
        };
        let position = PayloadPosition {
            variant: info.index,
            payload: field,
        };
        WrittenPayloads::new(self.program.declarations.types()).at(info.owner, position)
    }
}
