use crate::core::BindingId;
use crate::types::boxed_payload::BoxedPayload;
use crate::types::declarations::TypeDeclarations;
use crate::types::payload_position::PayloadPosition;
use crate::types::ty::Type;
use crate::types::variant_payloads::VariantPayloads;

#[derive(Clone, Copy)]
pub struct WrittenPayloads<'p> {
    types: &'p TypeDeclarations,
}

impl<'p> WrittenPayloads<'p> {
    pub fn new(types: &'p TypeDeclarations) -> Self {
        Self { types }
    }

    pub fn of(&self, owner: BindingId, variant: usize) -> Vec<&'p Type> {
        (0..)
            .map_while(|payload| self.at(owner, PayloadPosition { variant, payload }))
            .collect()
    }

    pub fn at(&self, owner: BindingId, position: PayloadPosition) -> Option<&'p Type> {
        let case = (self.types.enums().get(owner)?.variants).get(position.variant)?;
        let stored = *case.payload_types().get(position.payload)?;
        Some(VariantPayloads::new(self.types).written(BoxedPayload::at(owner, position), stored))
    }
}
