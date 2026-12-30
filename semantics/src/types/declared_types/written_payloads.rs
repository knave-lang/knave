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
        let definition = self.types.enums().get(owner);
        let case = definition.and_then(|definition| definition.variants.get(variant));
        let payloads = VariantPayloads::new(self.types);
        (case.into_iter())
            .flat_map(|case| case.payload_types().into_iter().enumerate())
            .map(|(payload, stored)| {
                let position = PayloadPosition { variant, payload };
                payloads.written(BoxedPayload::at(owner, position), stored)
            })
            .collect()
    }
}
