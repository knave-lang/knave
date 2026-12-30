use std::collections::BTreeSet;

use crate::core::BindingId;
use crate::types::boxed_payload::BoxedPayload;
use crate::types::declarations::TypeDeclarations;
use crate::types::declared_types::PayloadLabel;
use crate::types::enums::{EnumDefinition, VariantDefinition, VariantPayload};
use crate::types::fields::{FieldTraitPlan, FieldTraits};
use crate::types::payload_position::PayloadPosition;
use crate::types::ty::Type;

pub struct DeclarationsSettlement<'d> {
    types: &'d mut TypeDeclarations,
    field_traits: &'d mut FieldTraits,
}

impl<'d> DeclarationsSettlement<'d> {
    pub(in crate::types) fn new(
        types: &'d mut TypeDeclarations,
        field_traits: &'d mut FieldTraits,
    ) -> Self {
        Self {
            types,
            field_traits,
        }
    }

    pub(in crate::types) fn field_trait(self, binding: BindingId, plan: FieldTraitPlan) {
        self.field_traits.settle(binding, plan);
    }

    pub fn text(self, settled: impl Fn(BindingId, &str, &Type) -> Type) {
        self.types.structs.settle_text(&settled);
        self.field_traits.settle_text(&settled);
        let boxes = &self.types.inferred_boxes;
        let enums: Vec<BindingId> = self.types.enums.iter().map(|(owner, _)| owner).collect();
        for owner in enums {
            if let Some(definition) = self.types.enums.get_mut(owner) {
                Self::settle_enum((owner, definition), boxes, &settled);
            }
        }
    }

    fn settle_enum(
        (owner, definition): (BindingId, &mut EnumDefinition),
        boxes: &BTreeSet<BoxedPayload>,
        settled: &impl Fn(BindingId, &str, &Type) -> Type,
    ) {
        for (variant, case) in definition.variants.iter_mut().enumerate() {
            let payloads = (case.payload_types().into_iter().enumerate())
                .map(|(payload, stored)| {
                    let label = PayloadLabel::of(case, payload);
                    let position = PayloadPosition { variant, payload };
                    if boxes.contains(&BoxedPayload::at(owner, position)) {
                        stored.map_parts(|written| settled(owner, &label, written))
                    } else {
                        settled(owner, &label, stored)
                    }
                })
                .collect();
            Self::replace_payloads(case, payloads);
        }
    }

    fn replace_payloads(case: &mut VariantDefinition, settled: Vec<Type>) {
        match &mut case.payload {
            VariantPayload::None => {}
            VariantPayload::Positional(payloads) => *payloads = settled,
            VariantPayload::Named(fields) => {
                for ((_, payload), settled) in fields.iter_mut().zip(settled) {
                    *payload = settled;
                }
            }
        }
    }
}
