use crate::core::BindingId;
use crate::types::declarations::{BoxedPayload, PayloadPosition, TypeDeclarations};
use crate::types::ty::Type;

#[derive(Clone, Copy)]
pub(in crate::types) struct VariantPayloads<'a> {
    types: &'a TypeDeclarations,
}

impl<'a> VariantPayloads<'a> {
    pub(in crate::types) fn new(types: &'a TypeDeclarations) -> Self {
        Self { types }
    }

    pub(in crate::types) fn variant_count(&self, owner: BindingId) -> Option<usize> {
        self.types
            .enums
            .get(owner)
            .map(|definition| definition.variants.len())
    }

    pub(in crate::types) fn seen_by_patterns(
        &self,
        owner: BindingId,
        index: usize,
        stored: Vec<Type>,
    ) -> Vec<Type> {
        stored
            .into_iter()
            .enumerate()
            .map(|(payload, stored)| {
                let position = PayloadPosition {
                    variant: index,
                    payload,
                };
                self.seen_by_pattern(BoxedPayload::at(owner, position), stored)
            })
            .collect()
    }

    pub(in crate::types) fn seen_by_pattern(&self, payload: BoxedPayload, stored: Type) -> Type {
        match self.is_inferred_box(payload) {
            true => self.unboxed(&stored).clone(),
            false => stored,
        }
    }

    pub(in crate::types) fn written<'p>(
        &self,
        payload: BoxedPayload,
        stored: &'p Type,
    ) -> &'p Type {
        match self.is_inferred_box(payload) {
            true => self.unboxed(stored),
            false => stored,
        }
    }

    pub(in crate::types) fn is_inferred_box(&self, payload: BoxedPayload) -> bool {
        self.types.inferred_boxes.contains(&payload)
    }

    fn unboxed<'p>(&self, inferred_box: &'p Type) -> &'p Type {
        match inferred_box {
            Type::Named(_, arguments) if self.types.is_box(inferred_box) => &arguments[0],
            _ => panic!("an inferred box is a box of one type"),
        }
    }
}
